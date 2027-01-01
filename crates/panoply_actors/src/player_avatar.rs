//! Which character the player plays, and swapping it for another in play.

use bevy::{asset::AssetPath, prelude::*};
use panoply_exemplar::{CatalogServer, Exemplar};

use crate::{Actor, ActorRebuildAspects, PlayerActor};

/// The character the player plays. Changing it swaps the player's body and aspects where they
/// stand, and what play has put on them stays: their wounds and what they carry. Set in the entity
/// inspector or by a plan, to play as another species.
///
/// TODO(X46): a new game sets it, to the one the player chose.
#[derive(Resource, Reflect, Debug, Clone, PartialEq)]
#[reflect(Resource, Default)]
pub struct PlayerAvatar {
    /// The path of an actor's exemplar, such as `exemplars/characters.exem.json#Abigail`.
    pub exemplar: String,
}

impl Default for PlayerAvatar {
    fn default() -> Self {
        Self {
            exemplar: "exemplars/characters.exem.json#Abigail".into(),
        }
    }
}

impl PlayerAvatar {
    /// The exemplar's path, or `None` if it is not one, as while it is being typed.
    fn path(&self) -> Option<AssetPath<'static>> {
        let path = AssetPath::try_parse(&self.exemplar).ok()?;
        path.label().is_some().then(|| path.into_owned())
    }

    /// The exemplar, or `None` while its catalog loads or if its path is not one.
    pub(crate) fn load(&self, exemplars: &mut CatalogServer) -> Option<Handle<Exemplar>> {
        self.path()?;
        exemplars.get(&self.exemplar)
    }
}

/// Gives the player's actor the exemplar [`PlayerAvatar`] names, once its catalog has loaded. A
/// path that names none is tried once, and changes nothing.
pub(crate) fn swap_player_avatar(
    mut commands: Commands,
    avatar: Res<PlayerAvatar>,
    mut players: Query<(Entity, &mut Actor), With<PlayerActor>>,
    mut exemplars: CatalogServer,
    assets: Res<Assets<Exemplar>>,
    mut tried: Local<Option<PlayerAvatar>>,
) {
    if tried.as_ref() == Some(&*avatar) {
        return;
    }
    let Ok((entity, mut actor)) = players.single_mut() else {
        return;
    };
    let Some(exemplar) = avatar.load(&mut exemplars) else {
        return;
    };
    *tried = Some(avatar.clone());
    if actor.exemplar != exemplar && assets.contains(&exemplar) {
        actor.exemplar = exemplar;
        commands.entity(entity).insert(ActorRebuildAspects);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_half_typed_names_no_exemplar() {
        let path = |exemplar: &str| {
            let exemplar = exemplar.to_owned();
            PlayerAvatar { exemplar }.path()
        };
        assert!(PlayerAvatar::default().path().is_some());
        for typed in [
            "",
            "exemplars/characters",
            "exemplars/characters.exem.json#",
        ] {
            assert_eq!(path(typed), None, "{typed:?}");
        }
    }
}
