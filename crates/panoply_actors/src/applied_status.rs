//! The statuses on actors ([stats.md](../../../docs/stats.md), Statuses): each an entity of its own,
//! which rewrites the blows that land on its bearer and ends by the beat.

use bevy::prelude::*;

use crate::{
    combat_skill::draw_answer, intercept_blow, ActorStatus, BlowSoftening, BlowSwing, SkillClip,
    StatusEnd,
};

/// The actor a status is on. The status goes with it.
#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
#[relationship(relationship_target = Statuses)]
pub struct StatusOf(pub Entity);

/// The statuses on an actor.
#[derive(Component, Reflect, Debug, Default)]
#[reflect(Component)]
#[relationship_target(relationship = StatusOf, linked_spawn)]
pub struct Statuses(Vec<Entity>);

/// A status on an actor, with its own copy of what it is, so that editing the catalog changes the
/// next one.
#[derive(Component, Reflect, Debug, Clone, PartialEq)]
#[reflect(Component)]
pub struct AppliedStatus {
    pub status: ActorStatus,
    pub beats_left: u32,
    /// A blow has landed on its bearer since it began.
    pub blow_taken: bool,
    /// Its bearer plays one of these as the first blow meets it.
    pub answers: Vec<SkillClip>,
}

/// On an actor whose blow has just met a status that opens its striker, such as a guard. The next
/// beat closes it, whatever passes it, so only the action that follows the blow can use it.
#[derive(Component, Reflect, Debug, Default, Clone, Copy, PartialEq, Eq)]
#[reflect(Component, Default)]
pub struct LeftOpen;

/// The fight runs these on the statuses actors have, and a forecast on copies of its own.
impl AppliedStatus {
    pub(crate) fn new(status: ActorStatus) -> Self {
        Self {
            beats_left: status.beats,
            blow_taken: false,
            answers: Vec::new(),
            status,
        }
    }

    /// Has it meet a blow of `amount`, and returns what is left of the blow.
    pub(crate) fn meet_blow(&mut self, amount: f32) -> f32 {
        self.blow_taken = true;
        intercept_blow(amount, &self.status.interceptors)
    }

    /// Counts off a beat, once every blow of it has landed, and returns whether the status is over.
    pub(crate) fn end_beat(&mut self) -> bool {
        self.beats_left = self.beats_left.saturating_sub(1);
        let ended = match self.status.ends_on {
            StatusEnd::Nothing => false,
            StatusEnd::BlowTaken => self.blow_taken,
        };
        ended || self.beats_left == 0
    }
}

/// Puts `status` on `bearer`, who plays one of `answers` as a blow meets it, and returns its entity.
pub(crate) fn apply_status(
    world: &mut World,
    bearer: Entity,
    status: ActorStatus,
    answers: Vec<SkillClip>,
) -> Entity {
    world
        .spawn((
            Name::new(format!("Status:{}", status.name)),
            StatusOf(bearer),
            AppliedStatus {
                answers,
                ..AppliedStatus::new(status)
            },
        ))
        .id()
}

/// Whether `bearer` will play an answer to the next blow that lands on it.
pub(crate) fn will_answer(world: &World, bearer: Entity) -> bool {
    world.get::<Statuses>(bearer).is_some_and(|statuses| {
        statuses
            .iter()
            .filter_map(|status| world.get::<AppliedStatus>(status))
            .any(|applied| !applied.blow_taken && !applied.answers.is_empty())
    })
}

/// Whether a status on `bearer` would take anything off a blow.
pub(crate) fn defends(world: &World, bearer: Entity) -> bool {
    world.get::<Statuses>(bearer).is_some_and(|statuses| {
        statuses
            .iter()
            .filter_map(|status| world.get::<AppliedStatus>(status))
            .any(|applied| intercept_blow(1.0, &applied.status.interceptors) < 1.0)
    })
}

/// Has the statuses on `target` meet a blow of `amount` by `striker`, seen as `swing`, and returns
/// what is left of it, and what each took off. The first blow one meets has its bearer play an
/// answer that suits it. Every striker a status that opens them meets is left open.
///
/// Order does not matter while every interceptor takes a share, but for what each is said to take.
pub(crate) fn meet_blow(
    world: &mut World,
    striker: Entity,
    target: Entity,
    amount: f32,
    swing: BlowSwing,
) -> (f32, Vec<BlowSoftening>) {
    let on_target: Vec<Entity> = world
        .get::<Statuses>(target)
        .map(|statuses| statuses.iter().collect())
        .unwrap_or_default();
    let mut left = amount;
    let mut softened = Vec::new();
    let mut opens = false;
    for entity in on_target {
        let Some(mut applied) = world.get_mut::<AppliedStatus>(entity) else {
            continue;
        };
        let first = !applied.blow_taken;
        opens |= applied.status.opens_striker;
        let before = left;
        left = applied.meet_blow(left);
        softened.push(BlowSoftening {
            status: applied.status.name.clone(),
            took: before - left,
        });
        if first {
            let answers = applied.answers.clone();
            if let Some(answer) = draw_answer(world, &answers, swing.line) {
                world
                    .entity_mut(target)
                    .insert(answer.answer(swing.connects));
            }
        }
    }
    if opens {
        if let Ok(mut striker) = world.get_entity_mut(striker) {
            striker.insert(LeftOpen);
        }
    }
    (left, softened)
}

/// Closes every actor left open, as a beat begins, before its blows open others.
pub(crate) fn close_openings(world: &mut World) {
    let open: Vec<Entity> = world
        .query_filtered::<Entity, With<LeftOpen>>()
        .iter(world)
        .collect();
    for actor in open {
        world.entity_mut(actor).remove::<LeftOpen>();
    }
}

/// Ends the statuses whose time is up, as a beat ends, once every blow of it has landed.
pub(crate) fn count_down_statuses(world: &mut World) {
    let mut over = Vec::new();
    for (entity, mut applied) in world
        .query::<(Entity, &mut AppliedStatus)>()
        .iter_mut(world)
    {
        if applied.end_beat() {
            over.push(entity);
        }
    }
    for entity in over {
        world.despawn(entity);
    }
}
