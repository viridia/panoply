//! The sounds clips make, catalog entries (`*.clip_sounds.json`, D185): each is named for its clip,
//! and is heard from every actor that plays the clip, each time the clip passes it.

use bevy::{
    animation::AnimationEvent,
    annotations::{DisplayName, Step},
    gltf::Gltf,
    prelude::*,
};
use panoply_exemplar::{CatalogEntry, EntryCatalog, SoundFile};
use panoply_scenery::WorldSound;
use serde::{Deserialize, Serialize};

use crate::{Actor, ActorArmature};

const CATALOG: &str = "catalog/clips.clip_sounds.json";

/// The sounds of the clip its entry is named for, by the clips file's name for it.
#[derive(Asset, Reflect, Clone, Debug, Default)]
#[reflect(Default, @DisplayName("Clip sounds"))]
pub struct ClipSounds {
    #[reflect(@DisplayName("Sounds"))]
    pub sounds: Vec<ClipSound>,
}

impl CatalogEntry for ClipSounds {
    const EXTENSION: &'static str = "clip_sounds.json";
}

/// A sound at a time in a clip.
#[derive(Debug, Reflect, Clone, Serialize, Deserialize)]
#[reflect(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ClipSound {
    #[reflect(@DisplayName("Audio file"))]
    pub asset: SoundFile,

    /// When the clip makes it, in seconds from the clip's start.
    #[reflect(@Step(0.01), @DisplayName("Time"))]
    pub time: f32,

    /// Linear gain at close range.
    #[reflect(@Step(0.05), @DisplayName("Volume"))]
    pub volume: f32,
}

impl Default for ClipSound {
    fn default() -> Self {
        Self {
            asset: SoundFile::default(),
            time: 0.0,
            volume: 1.0,
        }
    }
}

/// The catalog, held so that it stays loaded.
#[derive(Resource)]
pub(crate) struct ClipSoundCatalog(Handle<EntryCatalog<ClipSounds>>);

pub(crate) fn load_clip_sounds(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(ClipSoundCatalog(server.load(CATALOG)));
}

/// A skeleton playing `clip` has reached a sound of it.
#[derive(AnimationEvent, Clone)]
pub(crate) struct ClipSounded {
    clip: AssetId<AnimationClip>,
    name: String,
    sound: WorldSound,
}

/// Gives clips their sounds, as Bevy's animation events, as a file of clips loads, and again as
/// either it or an entry changes, so that a time edited in the editor is heard at once.
pub(crate) fn set_clip_sounds(
    mut gltf_events: MessageReader<AssetEvent<Gltf>>,
    mut sound_events: MessageReader<AssetEvent<ClipSounds>>,
    catalog: Res<ClipSoundCatalog>,
    catalogs: Res<Assets<EntryCatalog<ClipSounds>>>,
    entries: Res<Assets<ClipSounds>>,
    gltfs: Res<Assets<Gltf>>,
    mut clips: ResMut<Assets<AnimationClip>>,
    server: Res<AssetServer>,
) {
    let loaded: Vec<AssetId<Gltf>> = gltf_events
        .read()
        .filter_map(|event| match event {
            AssetEvent::Added { id } | AssetEvent::Modified { id } => Some(*id),
            _ => None,
        })
        .collect();
    let sounds_changed = sound_events
        .read()
        .filter(|event| {
            matches!(
                event,
                AssetEvent::Added { .. } | AssetEvent::Modified { .. }
            )
        })
        .count()
        > 0;
    if loaded.is_empty() && !sounds_changed {
        return;
    }
    let Some(catalog) = catalogs.get(&catalog.0) else {
        return;
    };
    for (id, gltf) in gltfs.iter() {
        if !sounds_changed && !loaded.contains(&id) {
            continue;
        }
        for (name, entry) in catalog.entries() {
            let (Some(handle), Some(entry)) = (gltf.named_animations.get(name), entries.get(entry))
            else {
                continue;
            };
            if let Some(mut clip) = clips.get_mut(handle) {
                set_sounds(&mut clip, handle.id(), name, entry, &server);
            }
        }
    }
}

/// Replaces the sounds of `clip`, named `name`, with `entry`'s.
fn set_sounds(
    clip: &mut AnimationClip,
    id: AssetId<AnimationClip>,
    name: &str,
    entry: &ClipSounds,
    server: &AssetServer,
) {
    // A clip's events can be added but not removed, so it is made again without them.
    let mut silent = AnimationClip::default();
    *silent.curves_mut() = std::mem::take(clip.curves_mut());
    silent.set_duration(clip.duration());
    *clip = silent;
    for sound in &entry.sounds {
        if sound.asset.path().is_empty() {
            continue;
        }
        clip.add_event(
            sound.time,
            ClipSounded {
                clip: id,
                name: format!("{name}Sound"),
                sound: WorldSound {
                    source: server.load(sound.asset.path().to_owned()),
                    wait: 0.0,
                    volume: sound.volume,
                    speed: 1.0,
                },
            },
        );
    }
}

/// Plays a clip's sound where its actor is. A clip fading out keeps running, and so keeps reaching
/// its sounds, but the actor has stopped what made them, so only the clip it has turned to is
/// heard. A portrait's copy of an actor is silent.
pub(crate) fn play_clip_sound(
    sounded: On<ClipSounded>,
    mut commands: Commands,
    armatures: Query<(&ActorArmature, &AnimationTransitions, &BlendGraphHandle)>,
    graphs: Res<Assets<BlendGraph>>,
    actors: Query<&GlobalTransform, With<Actor>>,
) {
    let Ok((armature, transitions, graph)) = armatures.get(sounded.trigger().target) else {
        return;
    };
    let playing = transitions
        .get_main_animation()
        .and_then(|node| graphs.get(&graph.0)?.get(node));
    if !playing.is_some_and(
        |node| matches!(&node.node_type, BlendNodeType::Clip(clip) if clip.id() == sounded.clip),
    ) {
        return;
    }
    let Ok(transform) = actors.get(armature.actor()) else {
        return;
    };
    commands.spawn((
        Name::new(sounded.name.clone()),
        Transform::from_translation(transform.translation()),
        sounded.sound.clone(),
    ));
}

#[cfg(test)]
mod tests {
    use bevy::reflect::TypeRegistry;
    use panoply_exemplar::read_entries;
    use panoply_saga::FormulaQueue;

    use super::*;

    #[test]
    fn the_catalog_reads_and_a_volume_left_out_is_full() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets")
            .join(CATALOG);
        let mut registry = TypeRegistry::new();
        registry.register::<ClipSounds>();
        let entries: Vec<(String, ClipSounds)> = read_entries(
            &std::fs::read(file).unwrap(),
            &registry,
            &mut FormulaQueue::default(),
        )
        .unwrap();
        let (_, chop) = entries
            .iter()
            .find(|(label, _)| label == "KitchenWork")
            .unwrap();
        assert_eq!(chop.sounds[0].asset.path(), "sfx/knife-knock.ogg");
        assert_eq!(chop.sounds[0].volume, 1.0);
        assert!(chop.sounds[0].time > 0.0);
    }
}
