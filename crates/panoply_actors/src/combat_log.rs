//! A record of what happens in combat, for finding out why a fight went as it did. A development
//! aid: nothing in the game shows it, and it is off until a plan or a test sets
//! [`CombatLog::recording`].
//!
//! Whatever decides something in a fight tells [`log_combat`] as it happens, so the entries are in
//! the order things were decided in.

use bevy::prelude::*;

use crate::{CombatClock, PlayerTarget};

/// What has happened in combat while it was recording, the oldest first. It keeps everything until
/// it is cleared.
#[derive(Resource, Reflect, Debug, Default)]
#[reflect(Resource)]
pub struct CombatLog {
    pub recording: bool,
    pub entries: Vec<CombatLogEntry>,
}

#[derive(Reflect, Debug, Clone, PartialEq)]
pub struct CombatLogEntry {
    /// The clock's beat, which starts again at 0 with each fight.
    pub beat: u32,
    /// In the game's seconds, as its frame began.
    pub at: f32,
    pub event: CombatEvent,
}

#[derive(Reflect, Debug, Clone, PartialEq)]
pub enum CombatEvent {
    SkillUsed {
        user: LoggedActor,
        skill: String,
        /// Whom it is used on, the user perhaps.
        target: LoggedActor,
    },
    /// The player's press did nothing, or a skill they had queued was dropped; or a foe whose count
    /// is full held his blow for this beat.
    SkillRefused {
        user: LoggedActor,
        skill: String,
        reason: SkillRefusal,
    },
    /// A heavy blow has ended the player's skill before it landed.
    SkillInterrupted {
        user: LoggedActor,
        skill: String,
        by: LoggedActor,
    },
    /// A foe has committed to a move.
    MoveDrawn {
        foe: LoggedActor,
        skill: String,
        beats: u32,
        /// How far he had to reach to strike the player, which decides the moves he draws from.
        gap: f32,
    },
    HealthLost {
        /// Who struck the blow, or `None` for a script's damage.
        striker: Option<LoggedActor>,
        target: LoggedActor,
        /// Before anything on the target took some off.
        amount: f32,
        softened: Vec<BlowSoftening>,
        health_left: f32,
    },
    /// A foe has taken a place in the player's circle.
    PlaceTaken { foe: LoggedActor },
    /// The player has another target, or none.
    TargetChanged { target: Option<LoggedActor> },
    /// Damage has killed an actor.
    ActorDied { actor: LoggedActor },
}

/// An actor in the log, with its name, since it may be gone by the time the log is read.
#[derive(Reflect, Debug, Clone, PartialEq)]
pub struct LoggedActor {
    pub entity: Entity,
    /// Empty if it has none.
    pub name: String,
}

impl LoggedActor {
    pub(crate) fn new(world: &World, entity: Entity) -> Self {
        Self {
            entity,
            name: world
                .get::<Name>(entity)
                .map_or_else(String::new, |name| name.as_str().to_owned()),
        }
    }
}

/// What one status took off a blow.
#[derive(Reflect, Debug, Clone, PartialEq)]
pub struct BlowSoftening {
    pub status: String,
    pub took: f32,
}

/// Why a skill was not used.
#[derive(Reflect, Debug, Clone, Copy, PartialEq)]
pub enum SkillRefusal {
    UserDead,
    /// An action of the player's is playing out, and is not yet in its last beat.
    Acting,
    Recovering {
        beats_left: u32,
    },
    /// Something it needs of the fight does not hold, such as a foe engaged.
    TriggerClosed,
    /// It needs a foe, and was given none that offers an attack, as the dead do not.
    NoTarget,
    TargetDead,
    OutOfReach {
        gap: f32,
        reach: f32,
    },
    /// The foe is turned too far from the player to swing.
    FacingAway,
}

pub(crate) struct CombatLogPlugin;

impl Plugin for CombatLogPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<CombatLog>()
            .init_resource::<CombatLog>()
            .add_systems(Update, log_target.run_if(resource_changed::<PlayerTarget>));
    }
}

/// Adds the event that `event` builds to the log. While nothing is recording it is not built.
pub(crate) fn log_combat(world: &mut World, event: impl FnOnce(&World) -> CombatEvent) {
    // Worlds that tests build may have no log.
    if !world
        .get_resource::<CombatLog>()
        .is_some_and(|log| log.recording)
    {
        return;
    }
    let entry = CombatLogEntry {
        beat: world
            .get_resource::<CombatClock>()
            .map_or(0, |clock| clock.beat),
        // Not `Time`, which in a fixed tick lags the frame's, so that an entry could seem to come
        // before the one it follows.
        at: world
            .get_resource::<Time<Virtual>>()
            .map_or(0.0, |time| time.elapsed_secs()),
        event: event(world),
    };
    world.resource_mut::<CombatLog>().entries.push(entry);
}

/// Logs a new target, whatever set it, so up to a frame after what did.
fn log_target(target: Res<PlayerTarget>, mut commands: Commands) {
    let target = target.0;
    commands.queue(move |world: &mut World| {
        log_combat(world, |world| CombatEvent::TargetChanged {
            target: target.map(|target| LoggedActor::new(world, target)),
        });
    });
}
