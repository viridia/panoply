//! `self.talk` in scripts: whether the player has asked an actor to talk.

use bevy::prelude::*;
use panoply_saga::HostState;

/// Whether the player has asked the actor to talk, which `Conversant`'s `Converse` goal waits for,
/// as `self.talk.asked`. Set by its Talk interaction (`behaviors/standard.saga`), cleared as the
/// conversation ends.
#[derive(Component, Debug, Reflect, Clone, Default)]
#[reflect(Component, Default)]
pub struct Talk {
    pub asked: bool,
}

/// Registers `self.talk`, which effects write.
pub fn add_talk(host: &mut HostState) {
    host.add_writable_component::<Talk>("talk");
}
