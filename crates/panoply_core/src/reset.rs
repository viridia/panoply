//! Putting the world back to its authored state.

use bevy::prelude::*;

/// Puts everything play changed back to its authored state. Each crate observes it and resets what
/// it owns, in no set order, so an observer may find what another owns already gone.
///
/// It chooses no place: the player starts again where they stand, and the view stays. Whatever
/// wants them elsewhere moves them after triggering it.
#[derive(Event, Reflect, Clone, Copy, Debug, Default)]
#[reflect(Event, Default)]
pub struct ResetWorld;
