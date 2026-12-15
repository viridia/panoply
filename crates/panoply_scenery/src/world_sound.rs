//! Sounds made at a place in the world, as loud as their distance from the viewpoint makes them (D63).

use bevy::{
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
}

/// Within this distance of the viewpoint, in metres, a sound is at full volume.
const SOUND_NEAR: f32 = 2.;

/// At this distance from the viewpoint, in metres, and beyond, a sound is silent.
const SOUND_FAR: f32 = 16.;

/// The exponent of the curve between [`SOUND_NEAR`] and [`SOUND_FAR`].
const SOUND_FALLOFF: f32 = 1.9;

/// Shrinks positions so that every ear is within rodio's 1 unit of the emitter, where its
/// inverse-square falloff has no effect: [`sound_gain`] sets the loudness and the spatial sink only
/// pans, which depends on the ratio of the distances and so is unaffected by the scale. Rodio's
/// falloff measured from the camera would leave a chest 11 m away almost silent.
const SOUND_PAN_ONLY: SpatialScale = SpatialScale::new(0.001);

/// The gain of a sound of `volume`, `distance` metres from the viewpoint. Measured from the
/// viewpoint, which follows the player, so that zooming the camera does not change it.
fn sound_gain(volume: f32, distance: f32) -> f32 {
    let t = ((distance - SOUND_NEAR) / (SOUND_FAR - SOUND_NEAR)).clamp(0., 1.);
    volume * (1. - t).powf(SOUND_FALLOFF)
}

/// Starts each [`WorldSound`] whose wait is over, at the loudness its distance gives it then.
pub(crate) fn start_world_sounds(
    time: Res<Time>,
    viewpoint: Res<Viewpoint>,
    mut commands: Commands,
    mut sounds: Query<(Entity, &mut WorldSound, &Transform)>,
) {
    for (entity, mut sound, transform) in &mut sounds {
        sound.wait -= time.delta_secs();
        if sound.wait > 0. {
            continue;
        }
        let distance = viewpoint.position.distance(transform.translation);
        let gain = sound_gain(sound.volume, distance);
        if gain <= 0. {
            commands.entity(entity).despawn();
            continue;
        }
        commands.entity(entity).remove::<WorldSound>().insert((
            AudioPlayer::new(sound.source.clone()),
            PlaybackSettings {
                volume: Volume::Linear(gain),
                spatial: true,
                spatial_scale: Some(SOUND_PAN_ONLY),
                ..PlaybackSettings::DESPAWN
            },
        ));
    }
}
