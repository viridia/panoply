//! Loads and runs the quests SAGA modules declare ([`panoply_saga::quest`]).
//!
//! A quest is an entity of its own ([`run_quest`]), holding its stage as scripted state. Two
//! things move the stage: an action, asked for from outside ([`run_quest_action`], or a dialogue's
//! effect), and a `next` of the current stage whose condition holds. The conditions are cells of
//! [`Reactions`], alive only while their stage is current, so waiting costs only what noticing a
//! change costs.
//!
//! [`advance_quests`] runs once a frame, after the reaction pass, and takes each quest at most one
//! stage on. So a stage whose condition already holds as it begins lasts one frame, its `on enter`
//! run like any other, and stages that lead to each other in a circle cannot hang the game.

mod load;

use std::sync::Arc;

use bevy::{
    ecs::{lifecycle::HookContext, world::DeferredWorld},
    prelude::*,
};
use panoply_core::ResetWorld;
use panoply_saga::{
    CellId, Formula, ReactionPass, Reactions, SagaHost, VMError,
    quest::{QuestDecl, QuestInstance, QuestStage, RunningQuests},
    reactive::run_reactions,
    scripted::{self, MemberKind},
};

/// Runs the quests that `quests/index.quests.json` lists. Add it after `SagaPlugin`.
pub struct PanoplyQuestsPlugin;

impl Plugin for PanoplyQuestsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreStartup, load::load_quest_index)
            .add_systems(
                Update,
                (load::read_quest_index, load::run_loaded_quests).chain(),
            )
            .add_systems(ReactionPass, advance_quests.after(run_reactions))
            .add_observer(|_: On<ResetWorld>, mut commands: Commands| {
                commands.queue(restart_quests);
            });
    }
}

/// Runs every running quest again, unstarted, from the declaration it has. Each gets a new entity,
/// since [`run_quest`] on the old one would keep its stage, as for an edit.
fn restart_quests(world: &mut World) {
    let running: Vec<Entity> = world
        .resource::<RunningQuests>()
        .iter()
        .map(|(_, quest)| quest)
        .collect();
    for entity in running {
        let Some(instance) = world.get::<QuestInstance>(entity) else {
            continue;
        };
        let quest = instance.quest().clone();
        world.despawn(entity);
        run_quest(world, quest);
    }
}

/// How far a quest's stages have been acted on. The stage itself is the entity's scripted state
/// ([`quest_stage`]), which an action may have moved since.
#[derive(Component, Debug, Default)]
#[component(on_discard = remove_next_cells)]
pub struct QuestProgress {
    /// The stage last entered.
    entered: QuestStage,
    /// The stages that one leads to, each with the cell of its condition.
    next: Vec<(QuestStage, CellId)>,
}

fn remove_next_cells(mut world: DeferredWorld, context: HookContext) {
    let Some(mut progress) = world.get_mut::<QuestProgress>(context.entity) else {
        return;
    };
    let next = std::mem::take(&mut progress.next);
    if let Some(mut reactions) = world.get_resource_mut::<Reactions>() {
        for (_, cell) in next {
            reactions.remove(cell);
        }
    }
}

/// Runs `quest` on an entity: a new one, unstarted, or if a quest runs under its accessor already,
/// that one, as an edit to it. `None` if the module that declares it is gone.
pub fn run_quest(world: &mut World, quest: Arc<QuestDecl>) -> Option<Entity> {
    if let Some(entity) = world.resource::<RunningQuests>().get(&quest.accessor) {
        replace_quest(world, entity, quest)?;
        return Some(entity);
    }
    let state = quest.state_at(QuestStage::UNSTARTED)?;
    let mut entity = world.spawn((
        Name::new(quest.state.key.to_string()),
        QuestInstance::new(quest)?,
        QuestProgress::default(),
    ));
    scripted::insert(&mut entity, state);
    Some(entity.id())
}

/// Makes `quest` the declaration `entity` runs, at the stage of the same name as its old one's.
/// Stages are matched by name because the edit may have renumbered them. The quest was at the
/// stage already, so its conditions are watched afresh but its `on enter` does not run. If no
/// stage has the name now, the quest is unstarted again.
fn replace_quest(world: &mut World, entity: Entity, quest: Arc<QuestDecl>) -> Option<()> {
    let old = world.get::<QuestInstance>(entity)?.quest().clone();
    let entered = world.get::<QuestProgress>(entity)?.entered;
    let stage = quest_stage(world, entity)?;
    let renumbered = |stage| match old.stage(stage) {
        Some(declared) => quest.stage_named(&declared.name),
        None => Some(QuestStage::UNSTARTED),
    };
    let new_stage = renumbered(stage).unwrap_or_else(|| {
        warn!("Quest {} starts again: its stage is gone", quest.accessor);
        QuestStage::UNSTARTED
    });
    // Differing from the stage only if an action moved it since the last pass, and then the next
    // pass still enters it.
    let new_entered = if entered == stage {
        new_stage
    } else {
        renumbered(entered).unwrap_or_default()
    };

    let state = quest.state_at(new_stage)?;
    let instance = QuestInstance::new(quest.clone())?;
    let mut entity_mut = world.entity_mut(entity);
    if old.state.key != quest.state.key {
        scripted::remove(&mut entity_mut, &old.state.key, true);
    }
    scripted::insert(&mut entity_mut, state);
    entity_mut.insert((instance, Name::new(quest.state.key.to_string())));
    watch_stage(world, entity, new_entered);
    Some(())
}

/// The stage of the quest `entity`, or `None` if it is not one.
pub fn quest_stage(world: &World, entity: Entity) -> Option<QuestStage> {
    let quest = world.get::<QuestInstance>(entity)?.quest();
    let (_, state) = scripted::get(world, entity, &quest.state.key, true);
    state?.get(QuestDecl::STAGE)?.downcast_ref().copied()
}

fn set_stage(world: &mut World, entity: Entity, quest: &QuestDecl, stage: QuestStage) {
    if let Some(mut state) = scripted::get_mut(world, entity, &quest.state.key, true)
        && let Some(field) = state.get_mut(QuestDecl::STAGE)
        && let Some(current) = field.try_downcast_mut::<QuestStage>()
    {
        *current = stage;
    }
}

/// The quest `entity`, and the function of its member `name`.
fn quest_member(
    world: &World,
    entity: Entity,
    kind: MemberKind,
    name: &str,
) -> Result<(QuestInstance, usize), VMError> {
    let instance = world
        .get::<QuestInstance>(entity)
        .ok_or(VMError::MissingComponent("QuestInstance"))?;
    let index = instance
        .quest()
        .state
        .member(kind, name)
        .ok_or_else(|| VMError::MissingFunction(name.to_string()))?;
    Ok((instance.clone(), index))
}

/// Whether the quest `entity`'s fact `name` holds: one of its `derived`, or `unstarted`, `active`,
/// `completed` or `failed`.
pub fn quest_fact(world: &World, entity: Entity, name: &str) -> Result<bool, VMError> {
    let (instance, index) = quest_member(world, entity, MemberKind::Derived, name)?;
    let host = world.resource::<SagaHost>();
    instance
        .module()
        .run_formula(world, host.get(), entity, index)
}

/// Runs the quest `entity`'s action `name`. A stage it moves to is entered by the next
/// [`advance_quests`].
pub fn run_quest_action(world: &mut World, entity: Entity, name: &str) -> Result<(), VMError> {
    let (instance, index) = quest_member(world, entity, MemberKind::Action, name)?;
    let host = world.resource::<SagaHost>();
    let effects = instance
        .module()
        .run_effect(world, host.get(), entity, index)?;
    effects.apply(world);
    Ok(())
}

/// Takes each quest whose stage has a `next` that holds to that stage, and enters each stage newly
/// reached. An action that moved the stage since the last pass wins over a `next`.
pub fn advance_quests(world: &mut World) {
    let quests: Vec<Entity> = world
        .query_filtered::<Entity, With<QuestProgress>>()
        .iter(world)
        .collect();
    for entity in quests {
        // An `on enter` earlier in this loop may have despawned it.
        let (Some(stage), Some(progress)) = (
            quest_stage(world, entity),
            world.get::<QuestProgress>(entity),
        ) else {
            continue;
        };
        // Compared for difference, not increase: a restarted quest goes back.
        if stage != progress.entered {
            enter_stage(world, entity, stage);
            continue;
        }
        let reactions = world.resource::<Reactions>();
        let next = progress
            .next
            .iter()
            .find(|(_, cell)| reactions.value(*cell) == Some(true));
        if let Some(&(target, _)) = next
            && let Some(instance) = world.get::<QuestInstance>(entity)
        {
            let quest = instance.quest().clone();
            set_stage(world, entity, &quest, target);
            enter_stage(world, entity, target);
        }
    }
}

/// Makes `stage` the one last entered, its conditions' cells replacing those of the one before.
fn watch_stage(world: &mut World, entity: Entity, stage: QuestStage) {
    let (Some(instance), Some(progress)) = (
        world.get::<QuestInstance>(entity).cloned(),
        world.get::<QuestProgress>(entity),
    ) else {
        return;
    };
    let old = progress.next.clone();
    let mut reactions = world.resource_mut::<Reactions>();
    for (_, cell) in old {
        reactions.remove(cell);
    }
    let next = instance
        .quest()
        .stage(stage)
        .into_iter()
        .flat_map(|declared| &declared.next)
        .map(|next| {
            let when = Formula::in_module(
                instance.module().clone(),
                next.when.index,
                next.when.source.as_str(),
            );
            (next.target, reactions.add(entity, when))
        })
        .collect();
    if let Some(mut progress) = world.get_mut::<QuestProgress>(entity) {
        progress.entered = stage;
        progress.next = next;
    }
}

/// Watches the conditions of `stage`, newly reached, and runs its `on enter`. One that fails is
/// logged and not tried again, and the quest goes on.
fn enter_stage(world: &mut World, entity: Entity, stage: QuestStage) {
    // Before the `on enter`, which may despawn the quest, taking the new cells with it.
    watch_stage(world, entity, stage);
    let Some(instance) = world.get::<QuestInstance>(entity).cloned() else {
        return;
    };
    let quest = instance.quest();
    let Some(declared) = quest.stage(stage) else {
        return;
    };
    debug!("Quest {} reached {}", quest.accessor, declared.name);
    if let Some(index) = declared.on_enter {
        let host = world.resource::<SagaHost>();
        match instance
            .module()
            .run_effect(world, host.get(), entity, index)
        {
            Ok(effects) => effects.apply(world),
            Err(err) => error!(
                "Quest {}: {}'s `on enter` failed: {err}",
                quest.accessor, declared.name
            ),
        }
    }
}
