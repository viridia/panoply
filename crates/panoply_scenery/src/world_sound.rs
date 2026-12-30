//! Sounds made at a place in the world, as loud as their distance from the viewpoint makes them (D63).

use bevy::{
    annotations::{Step, Unit},
    audio::{SpatialScale, Volume},
    prelude::*,
};
use panoply_core::Viewpoint;

/// A sound to be played once at its entity's `Transform`, which is in the world's coordinates. An
/// entity of its own, despawned once heard, so that a sound already on its way is heard whatever
/// becomes of what made it. Its file should be loading before it is spawned, to be ready to play.
#[derive(Component, Debug, Clone)]
#[require(Transform)]
pub struct WorldSound {
    pub source: Handle<AudioSource>,
    /// Seconds left before it starts.
    pub wait: f32,
    /// Linear gain at close range.
    pub volume: f32,
    /// How fast it plays, and so its pitch: 1 is the file's own.
    pub speed: f32,
}

/// How sounds fade with distance from the viewpoint, which follows the player, so that zooming the
/// camera does not change them. A resource so that it can be tuned by ear in the inspector.
#[derive(Resource, Reflect, Debug, Clone)]
#[reflect(Resource, Default)]
pub struct SoundFalloff {
    /// Within this distance, a sound is at full volume.
    #[reflect(@Step(0.5), @Unit("m"))]
    pub near: f32,
    /// From this distance on, a sound is silent.
    #[reflect(@Step(0.5), @Unit("m"))]
    pub far: f32,
    /// The exponent of the curve between the two: higher fades sooner.
    #[reflect(@Step(0.1))]
    pub exponent: f32,
}

impl Default for SoundFalloff {
    fn default() -> Self {
        Self {
            near: 2.,
            far: 16.,
            exponent: 1.9,
        }
    }
}

impl SoundFalloff {
    /// The gain of a sound `distance` metres from the viewpoint.
    fn gain(&self, distance: f32) -> f32 {
        self.gain_between(self.near, self.far, distance)
    }

    /// As [`SoundFalloff::gain`], for a sound with distances of its own.
    pub(crate) fn gain_between(&self, near: f32, far: f32, distance: f32) -> f32 {
        if distance >= far {
            0.
        } else if distance <= near {
            1.
        } else {
            ((far - distance) / (far - near)).powf(self.exponent)
        }
    }
}

/// Shrinks positions so that every ear is within rodio's 1 unit of the emitter, where its
/// inverse-square falloff has no effect: [`SoundFalloff`] sets the loudness and the spatial sink only
/// pans, which depends on the ratio of the distances and so is unaffected by the scale. Rodio's
/// falloff measured from the camera would leave a chest 11 m away almost silent.
pub(crate) const SOUND_PAN_ONLY: SpatialScale = SpatialScale::new(0.001);

/// Starts each [`WorldSound`] whose wait is over, at the loudness its distance gives it then. In
/// the planning view, which draws none of what makes them, they go unheard.
pub(crate) fn start_world_sounds(
    time: Res<Time>,
    viewpoint: Res<Viewpoint>,
    falloff: Res<SoundFalloff>,
    mut commands: Commands,
    mut sounds: Query<(Entity, &mut WorldSound, &Transform)>,
) {
    for (entity, mut sound, transform) in &mut sounds {
        sound.wait -= time.delta_secs();
        if sound.wait > 0. {
            continue;
        }
        let distance = viewpoint.position.distance(transform.translation);
        let gain = sound.volume * falloff.gain(distance);
        if gain <= 0. || viewpoint.is_planning() {
            commands.entity(entity).despawn();
            continue;
        }
        commands.entity(entity).remove::<WorldSound>().insert((
            AudioPlayer::new(sound.source.clone()),
            PlaybackSettings {
                volume: Volume::Linear(gain),
                speed: sound.speed,
                spatial: true,
                spatial_scale: Some(SOUND_PAN_ONLY),
                ..PlaybackSettings::DESPAWN
            },
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gain_falls_from_full_to_silent_between_the_distances() {
        let falloff = SoundFalloff::default();
        let gain = |distance| falloff.gain_between(10., 24., distance);
        assert_eq!((gain(0.), gain(10.), gain(24.)), (1., 1., 0.));
        assert!(gain(12.) > gain(20.) && gain(20.) > 0.);
    }

    /// As an edit may leave them for a moment.
    #[test]
    fn distances_that_cross_still_give_a_gain() {
        let falloff = SoundFalloff::default();
        for (near, far) in [(8., 8.), (10., 4.)] {
            for distance in [0., 4., 8., 9., 12.] {
                let gain = falloff.gain_between(near, far, distance);
                assert!(
                    (0. ..=1.).contains(&gain),
                    "{near} {far} {distance}: {gain}"
                );
            }
        }
    }
}
