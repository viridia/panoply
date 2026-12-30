//! The flinch: an actor's torso knocked by each blow it survives, over whatever clip it plays. It
//! is a damped spring, so blows in quick succession add up.

use std::f32::consts::TAU;

use bevy::{
    annotations::{Step, Unit, ValueRange},
    prelude::*,
};

use crate::{ActorArmature, BlowLine};

/// How flinches look. A resource so that it can be tuned in the inspector.
#[derive(Resource, Reflect, Debug, Clone)]
#[reflect(Resource, Default)]
pub struct FlinchStyle {
    /// How far a blow that took all of an actor's health would turn it. One that takes a tenth
    /// turns it a tenth as far.
    #[reflect(@Step(5.0), @Unit("°"))]
    pub strength: f32,
    /// The farthest the torso turns, however many blows add up.
    #[reflect(@Step(1.0), @Unit("°"))]
    pub limit: f32,
    /// How many times a second the torso would swing back and forth if nothing damped it: higher is
    /// quicker and stiffer.
    #[reflect(@Step(0.1), @Unit("Hz"), @ValueRange(0.5..=10.0))]
    pub frequency: f32,
    /// How soon the swinging dies: near 0 it wobbles on, near 1 it returns without passing rest.
    #[reflect(@Step(0.05), @ValueRange(0.05..=0.95))]
    pub damping: f32,
}

impl Default for FlinchStyle {
    fn default() -> Self {
        Self {
            strength: 100.0,
            limit: 25.0,
            frequency: 2.5,
            damping: 0.45,
        }
    }
}

/// Below these, in radians and radians per second, a flinch is over.
const REST_ANGLE: f32 = 0.002;
const REST_SPEED: f32 = 0.02;

/// How far an actor's torso is turned from its clip's pose. Both are about an axis in the world's
/// space, the length being the angle in radians.
#[derive(Component, Reflect, Debug, Default, Clone, Copy, PartialEq)]
#[reflect(Component, Default)]
pub struct Flinch {
    turned: Vec3,
    speed: Vec3,
}

impl Flinch {
    /// Sets the torso swinging by `push`, from [`blow_push`].
    pub(crate) fn kick(&mut self, push: Vec3, style: &FlinchStyle) {
        let damping = style.damping;
        // A spring struck at rest swings out to its speed over its frequency, times this.
        let reached = (-damping / (1.0 - damping * damping).sqrt() * damping.acos()).exp();
        self.speed += push * style.strength.to_radians() * style.frequency * TAU / reached;
    }

    /// Moves the spring on by `dt` seconds. The motion is worked out exactly, not stepped, so it is
    /// the same at any frame rate.
    fn swing(&mut self, dt: f32, style: &FlinchStyle) {
        let natural = style.frequency * TAU;
        let decay = style.damping * natural;
        let damped = natural * (1.0 - style.damping * style.damping).sqrt();
        let (sin, cos) = (damped * dt).sin_cos();
        let Self { turned, speed } = *self;
        let left = (-decay * dt).exp();
        self.turned = left * (turned * cos + (speed + decay * turned) / damped * sin);
        self.speed =
            left * (speed * cos - (decay * speed + natural * natural * turned) / damped * sin);
        self.turned = self.turned.clamp_length_max(style.limit.to_radians());
        if self.turned.length() < REST_ANGLE && self.speed.length() < REST_SPEED {
            *self = Self::default();
        }
    }
}

/// How a blow turns the torso: an axis in the world's space, as long as `share`, the part of the
/// target's max health it took. `toward` is the way across the ground from the striker to the
/// target, and `facing` the target's.
///
/// A blow down on the head bows it. One across pushes it back, and drags the near side of the body
/// along with the blade, from the striker's right to their left; so it turns away from the blade,
/// from whichever side it is struck. One straight at it only pushes it back.
pub(crate) fn blow_push(line: BlowLine, toward: Vec3, facing: f32, share: f32) -> Vec3 {
    // Turning about `up × way` tips the head that way.
    let tip = |way: Vec3| Vec3::Y.cross(way.with_y(0.0).normalize_or_zero());
    let turn = match line {
        BlowLine::Down => tip(Quat::from_rotation_y(facing) * Vec3::Z),
        BlowLine::Across => (tip(toward) * 0.6 - Vec3::Y * 0.8).normalize(),
        BlowLine::Straight => tip(toward),
    };
    turn * share
}

pub(crate) fn swing_flinches(
    time: Res<Time>,
    style: Res<FlinchStyle>,
    mut flinches: Query<&mut Flinch>,
) {
    for mut flinch in &mut flinches {
        if *flinch != Flinch::default() {
            flinch.swing(time.delta_secs(), &style);
        }
    }
}

/// The torso's bones, on the root of an actor's skeleton, each taking an equal part of the flinch.
#[derive(Component, Debug)]
pub(crate) struct FlinchBones([FlinchBone; 2]);

#[derive(Debug)]
struct FlinchBone {
    entity: Entity,
    /// The rotation its clip gave it, and the one a flinch made of that.
    turned: Option<(Quat, Quat)>,
}

impl FlinchBones {
    /// Of the skeleton whose bones are `bones`; `None` if it is one without a chest, as a dog's.
    pub(crate) fn find<'a>(bones: impl Iterator<Item = (Entity, &'a Name)>) -> Option<Self> {
        let (mut spine, mut ribs) = (None, None);
        for (entity, name) in bones {
            match name.as_str() {
                "spine" => spine = Some(entity),
                "ribs" => ribs = Some(entity),
                _ => {}
            }
        }
        let bone = |entity| FlinchBone {
            entity,
            turned: None,
        };
        Some(Self([bone(spine?), bone(ribs?)]))
    }
}

/// Turns the torso of each actor that flinches, once its clip has posed it.
pub(crate) fn bend_flinching(
    mut skeletons: Query<(&ActorArmature, &mut FlinchBones)>,
    flinches: Query<&Flinch>,
    mut bones: Query<(&mut Transform, &ChildOf)>,
    places: Query<&GlobalTransform>,
) {
    for (armature, mut torso) in &mut skeletons {
        let turned = flinches
            .get(armature.actor())
            .map_or(Vec3::ZERO, |flinch| flinch.turned);
        if turned == Vec3::ZERO && torso.0.iter().all(|bone| bone.turned.is_none()) {
            continue;
        }
        let part = Quat::from_scaled_axis(turned / torso.0.len() as f32);
        for bone in &mut torso.0 {
            let Ok((mut transform, parent)) = bones.get_mut(bone.entity) else {
                continue;
            };
            // A clip with no curve for the bone leaves it as the last flinch did, which would add
            // up frame after frame.
            let posed = match bone.turned {
                Some((posed, bent)) if transform.rotation == bent => posed,
                _ => transform.rotation,
            };
            if turned == Vec3::ZERO {
                transform.rotation = posed;
                bone.turned = None;
                continue;
            }
            // Where its parent was last frame, near enough for a turn this small.
            let around = places
                .get(parent.parent())
                .map_or(Quat::IDENTITY, GlobalTransform::rotation);
            let bent = (around.inverse() * part * around * posed).normalize();
            transform.rotation = bent;
            bone.turned = Some((posed, bent));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Struck by one ahead, facing +Z.
    fn struck(line: BlowLine) -> Vec3 {
        blow_push(line, Vec3::NEG_Z, 0.0, 0.2)
    }

    /// Where a push takes what points along `from`.
    fn moved(push: Vec3, from: Vec3) -> Vec3 {
        Quat::from_scaled_axis(push) * from - from
    }

    #[test]
    fn a_blow_turns_the_torso_from_the_blade_or_bows_it() {
        // One facing +Z has their right at -X.
        let across = struck(BlowLine::Across);
        assert!(moved(across, Vec3::Z).x < 0.0, "turned to the right");
        assert!(moved(across, Vec3::Y).z < 0.0, "pushed back");
        let down = struck(BlowLine::Down);
        assert!(moved(down, Vec3::Y).z > 0.0, "bowed");
        assert_eq!(moved(down, Vec3::Z).x, 0.0);
        let straight = struck(BlowLine::Straight);
        assert!(moved(straight, Vec3::Y).z < 0.0, "pushed back");
        assert_eq!(moved(straight, Vec3::Z).x, 0.0);
        // From behind, across pushes them forward.
        let behind = blow_push(BlowLine::Across, Vec3::Z, 0.0, 0.2);
        assert!(moved(behind, Vec3::Y).z > 0.0);
    }

    #[test]
    fn a_flinch_reaches_its_strength_and_settles_at_any_frame_rate() {
        let style = FlinchStyle::default();
        for rate in [20.0, 60.0, 240.0] {
            let mut flinch = Flinch::default();
            flinch.kick(struck(BlowLine::Down), &style);
            let mut most: f32 = 0.0;
            for _ in 0..(2.0 * rate) as u32 {
                flinch.swing(1.0 / rate, &style);
                most = most.max(flinch.turned.length().to_degrees());
            }
            // A fifth of the health, a fifth of the strength.
            assert!((most - 20.0).abs() < 1.5, "{most}° at {rate} fps");
            assert_eq!(flinch, Flinch::default(), "at {rate} fps");
        }
    }

    #[test]
    fn blows_add_up_to_the_limit() {
        let style = FlinchStyle::default();
        let mut flinch = Flinch::default();
        let mut most: f32 = 0.0;
        for _ in 0..3 {
            flinch.kick(struck(BlowLine::Down), &style);
            flinch.swing(0.05, &style);
            most = most.max(flinch.turned.length().to_degrees());
        }
        assert!((most - style.limit).abs() < 0.01, "{most}°");
    }

    /// A clip that leaves the spine alone does not write it again each frame.
    #[test]
    fn a_bone_no_clip_moves_returns_to_its_pose() {
        let mut world = World::new();
        let actor = world
            .spawn(Flinch {
                turned: Vec3::X * 0.2,
                speed: Vec3::ZERO,
            })
            .id();
        let pose = Transform::from_rotation(Quat::from_rotation_z(0.3));
        let hips = world
            .spawn(GlobalTransform::from_rotation(Quat::from_rotation_y(1.0)))
            .id();
        let spine = world.spawn((pose, ChildOf(hips))).id();
        let ribs = world.spawn((pose, ChildOf(spine))).id();
        let bones = [spine, ribs].map(|entity| FlinchBone {
            entity,
            turned: None,
        });
        world.spawn((ActorArmature::of(actor), FlinchBones(bones)));
        let rotation = |world: &World| world.get::<Transform>(spine).unwrap().rotation;
        for _ in 0..3 {
            world.run_system_cached(bend_flinching).unwrap();
            let bent = rotation(&world).angle_between(pose.rotation);
            assert!((bent - 0.1).abs() < 1e-3, "{bent}");
        }
        world.entity_mut(actor).insert(Flinch::default());
        world.run_system_cached(bend_flinching).unwrap();
        assert_eq!(rotation(&world), pose.rotation);
    }
}
