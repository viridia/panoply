//! The `AmbientSound` aspect: scenery that sounds for as long as it is near the view, as a fire
//! crackles and a river runs.

use bevy::{
    annotations::{DisplayName, Step, Unit},
    audio::{GlobalVolume, Volume},
    platform::collections::HashMap,
    prelude::*,
};
use panoply_core::Viewpoint;
use panoply_exemplar::{annotations::AspectIcon, *};

use crate::{
    precinct::Precinct,
    world_sound::{SoundFalloff, SOUND_PAN_ONLY},
};

/// A looping sound a fixture or wall makes, heard near it.
#[derive(Component, Debug, Reflect, Clone)]
#[reflect(Aspect, Default)]
#[reflect(@AspectIcon("editor/icons/lucide/volume-2.png"))]
pub struct AmbientSound {
    #[reflect(@DisplayName("Audio file"))]
    pub asset: SoundFile,

    /// Linear gain at close range.
    #[reflect(@Step(0.05), @DisplayName("Volume"))]
    pub volume: f32,

    /// Within this distance of the view, the sound is at full volume.
    #[reflect(@Step(0.5), @Unit("m"), @DisplayName("Full within"))]
    pub near: f32,

    /// From this distance on, the sound is silent.
    #[reflect(@Step(0.5), @Unit("m"), @DisplayName("Heard to"))]
    pub far: f32,
}

impl Default for AmbientSound {
    fn default() -> Self {
        let falloff = SoundFalloff::default();
        Self {
            asset: SoundFile::default(),
            volume: 1.,
            near: falloff.near,
            far: falloff.far,
        }
    }
}

impl NativeAspect for AmbientSound {
    type Config = Self;
    const KINDS: &'static [InstanceKind] = &[InstanceKind::Wall, InstanceKind::Fixture];
}

/// The one loop playing a sound file for all the [`AmbientSound`]s of it in earshot. One each would
/// play the same recording over itself a moment apart, which rings hollow, and a river's markers
/// would grow louder the more of them there are.
#[derive(Component)]
pub(crate) struct AmbientLoop {
    path: String,
}

/// What a file's loop should sound like, from the sources of it in earshot.
#[derive(Default, Debug)]
struct AmbientMix {
    /// The loudest source's gain.
    gain: f32,
    /// The sources' gains, summed.
    total: f32,
    /// The sources' positions, each times its gain, summed.
    weighted: Vec3,
}

impl AmbientMix {
    fn add(&mut self, position: Vec3, gain: f32) {
        self.gain = self.gain.max(gain);
        self.total += gain;
        self.weighted += position * gain;
    }

    /// Where the loop is heard from: among its sources, nearest the loudest.
    fn position(&self) -> Vec3 {
        self.weighted / self.total
    }
}

/// Keeps a loop playing for each sound file with a source in earshot in the viewpoint's realm, its
/// loudness and place following the view, and ends those with none: their sources out of earshot,
/// edited away, or gone with their precinct. The planning view is silent, since it draws none of
/// what makes the sounds.
pub(crate) fn play_ambient_sounds(
    mut commands: Commands,
    viewpoint: Res<Viewpoint>,
    falloff: Res<SoundFalloff>,
    global_volume: Res<GlobalVolume>,
    server: Res<AssetServer>,
    sources: Query<(&AmbientSound, &GlobalTransform, &ChildOf)>,
    precincts: Query<&Precinct>,
    mut loops: Query<(
        Entity,
        &AmbientLoop,
        &mut Transform,
        Option<&mut SpatialAudioSink>,
    )>,
) {
    let mut mixes: HashMap<&str, AmbientMix> = HashMap::default();
    for (sound, transform, parent) in &sources {
        // Another realm's precincts, loaded for a portal, have coordinates of their own.
        let here = precincts
            .get(parent.parent())
            .is_ok_and(|precinct| Some(precinct.realm) == viewpoint.realm);
        if !here || viewpoint.is_planning() || sound.asset.is_empty() {
            continue;
        }
        let position = transform.translation();
        let distance = viewpoint.position.distance(position);
        let gain = sound.volume * falloff.gain_between(sound.near, sound.far, distance);
        if gain > 0. {
            mixes
                .entry(sound.asset.path())
                .or_default()
                .add(position, gain);
        }
    }

    for (entity, playing, mut transform, sink) in &mut loops {
        let Some(mix) = mixes.remove(playing.path.as_str()) else {
            commands.entity(entity).despawn();
            continue;
        };
        transform.set_if_neq(Transform::from_translation(mix.position()));
        // None until its file has loaded.
        if let Some(mut sink) = sink {
            sink.set_volume(Volume::Linear(mix.gain) * global_volume.volume);
        }
    }

    for (path, mix) in mixes {
        commands.spawn((
            Name::new("AmbientLoop"),
            AmbientLoop {
                path: path.to_owned(),
            },
            Transform::from_translation(mix.position()),
            AudioPlayer::new(server.load(path.to_owned())),
            PlaybackSettings {
                volume: Volume::Linear(mix.gain),
                spatial: true,
                spatial_scale: Some(SOUND_PAN_ONLY),
                ..PlaybackSettings::LOOP
            },
        ));
    }
}

#[cfg(test)]
mod tests {
    use bevy::{asset::AssetPlugin, camera::visibility::RenderLayers};
    use panoply_core::DETAIL_MAX_DISTANCE;
    use rapier3d::prelude::RigidBodyHandle;

    use super::*;

    #[test]
    fn sources_of_one_sound_are_as_loud_as_the_loudest_and_heard_from_among_them() {
        let mut mix = AmbientMix::default();
        mix.add(Vec3::ZERO, 0.6);
        mix.add(Vec3::X * 4., 0.2);
        assert_eq!(mix.gain, 0.6);
        assert!(mix.position().abs_diff_eq(Vec3::X, 1e-5));
    }

    fn precinct(world: &mut World, realm: Entity) -> Entity {
        world
            .spawn(Precinct {
                realm,
                render_layer: RenderLayers::default(),
                coords: IVec2::ZERO,
                visible: true,
                asset: None,
                physics: RigidBodyHandle::invalid(),
            })
            .id()
    }

    /// Two fires at `x` 0 and 4 in the viewpoint's realm, and a river at 0 in another: one loop,
    /// the fires', which ends out of earshot, and again as the precinct goes.
    #[test]
    fn a_sound_loops_once_while_a_source_is_in_earshot_in_this_realm() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<AudioSource>()
            .init_resource::<GlobalVolume>()
            .init_resource::<SoundFalloff>()
            .init_resource::<Viewpoint>()
            .add_systems(Update, play_ambient_sounds);
        let world = app.world_mut();
        let (here, elsewhere) = (world.spawn_empty().id(), world.spawn_empty().id());
        world.resource_mut::<Viewpoint>().realm = Some(here);
        let home = precinct(world, here);
        let away = precinct(world, elsewhere);
        for (parent, file, x) in [
            (home, "fire.ogg", 0.),
            (home, "fire.ogg", 4.),
            (away, "river.ogg", 0.),
        ] {
            world.spawn((
                AmbientSound {
                    asset: SoundFile::new(file),
                    ..default()
                },
                GlobalTransform::from_xyz(x, 0., 0.),
                ChildOf(parent),
            ));
        }
        let playing = |app: &mut App, x: f32| {
            app.world_mut().resource_mut::<Viewpoint>().position = Vec3::X * x;
            app.update();
            let world = app.world_mut();
            let mut loops = world.query::<&AmbientLoop>();
            loops
                .iter(world)
                .map(|playing| playing.path.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(playing(&mut app, 0.), ["fire.ogg"]);
        assert_eq!(playing(&mut app, 4.), ["fire.ogg"]);
        assert!(playing(&mut app, 40.).is_empty());
        assert_eq!(playing(&mut app, 0.), ["fire.ogg"]);
        let zoom = |app: &mut App, distance: f32| {
            app.world_mut().resource_mut::<Viewpoint>().camera_distance = distance;
        };
        zoom(&mut app, DETAIL_MAX_DISTANCE * 2.);
        assert!(playing(&mut app, 0.).is_empty());
        zoom(&mut app, DETAIL_MAX_DISTANCE);
        assert_eq!(playing(&mut app, 0.), ["fire.ogg"]);
        app.world_mut().despawn(home);
        assert!(playing(&mut app, 0.).is_empty());
    }
}
