//! Runs the quests SAGA modules declare ([`panoply_saga::quest`]).
//!
//! A quest is an entity of its own ([`spawn_quest`]), holding its stage as scripted state. Two
//! things move the stage: an action, asked for from outside ([`run_quest_action`]), and a `next`
//! of the current stage whose condition holds. The conditions are cells of [`Reactions`], alive
//! only while their stage is current, so waiting costs only what noticing a change costs.
//!
//! [`advance_quests`] runs once a frame, after the reaction pass, and takes each quest at most one
//! stage on. So a stage whose condition already holds as it begins lasts one frame, its `on enter`
//! run like any other, and stages that lead to each other in a circle cannot hang the game.

use std::sync::Arc;

use bevy::{
    ecs::{lifecycle::HookContext, world::DeferredWorld},
    prelude::*,
};
use panoply_saga::{
    CellId, Formula, ReactionPass, Reactions, SagaHost, ScriptModule, VMError,
    quest::{QuestDecl, QuestStage},
    reactive::run_reactions,
    scripted::{self, MemberKind},
};

pub struct PanoplyQuestsPlugin;

impl Plugin for PanoplyQuestsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(ReactionPass, advance_quests.after(run_reactions));
    }
}

/// A quest and how far its stages have been acted on. The stage itself is the entity's scripted
/// state ([`quest_stage`]), which an action may have moved since.
#[derive(Component, Debug)]
#[component(on_discard = remove_next_cells)]
pub struct QuestProgress {
    quest: Arc<QuestDecl>,
    /// The module that declares it, held because the declaration refers to it only weakly.
    module: Arc<ScriptModule>,
    /// The stage last entered.
    entered: QuestStage,
    /// The stages that one leads to, each with the cell of its condition.
    next: Vec<(QuestStage, CellId)>,
}

impl QuestProgress {
    pub fn quest(&self) -> &Arc<QuestDecl> {
        &self.quest
    }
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

/// Spawns `quest`, unstarted. `None` if the module that declares it is gone.
pub fn spawn_quest(world: &mut World, quest: &Arc<QuestDecl>) -> Option<Entity> {
    let module = quest.state.module()?;
    let state = quest.state_at(QuestStage::UNSTARTED)?;
    let mut entity = world.spawn((
        Name::new(quest.state.key.to_string()),
        QuestProgress {
            quest: quest.clone(),
            module,
            entered: QuestStage::UNSTARTED,
            next: Vec::new(),
        },
    ));
    scripted::insert(&mut entity, state);
    Some(entity.id())
}

/// The stage of the quest `entity`, or `None` if it is not one.
pub fn quest_stage(world: &World, entity: Entity) -> Option<QuestStage> {
    let progress = world.get::<QuestProgress>(entity)?;
    let (_, state) = scripted::get(world, entity, &progress.quest.state.key, true);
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

/// The function of the quest `entity`'s member `name`, and the module it is in.
fn quest_member(
    world: &World,
    entity: Entity,
    kind: MemberKind,
    name: &str,
) -> Result<(Arc<ScriptModule>, usize), VMError> {
    let progress = world
        .get::<QuestProgress>(entity)
        .ok_or(VMError::MissingComponent("QuestProgress"))?;
    let index = progress
        .quest
        .state
        .member(kind, name)
        .ok_or_else(|| VMError::MissingFunction(name.to_string()))?;
    Ok((progress.module.clone(), index))
}

/// Whether the quest `entity`'s fact `name` holds: one of its `derived`, or `unstarted`, `active`,
/// `completed` or `failed`.
pub fn quest_fact(world: &World, entity: Entity, name: &str) -> Result<bool, VMError> {
    let (module, index) = quest_member(world, entity, MemberKind::Derived, name)?;
    let host = world.resource::<SagaHost>();
    module.run_formula(world, host.get(), entity, index)
}

/// Runs the quest `entity`'s action `name`. A stage it moves to is entered by the next
/// [`advance_quests`].
pub fn run_quest_action(world: &mut World, entity: Entity, name: &str) -> Result<(), VMError> {
    let (module, index) = quest_member(world, entity, MemberKind::Action, name)?;
    let host = world.resource::<SagaHost>();
    let effects = module.run_effect(world, host.get(), entity, index)?;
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
        if let Some(&(target, _)) = next {
            let quest = progress.quest.clone();
            set_stage(world, entity, &quest, target);
            enter_stage(world, entity, target);
        }
    }
}

/// Replaces the cells of the quest's last stage with `stage`'s, and runs its `on enter`. One that
/// fails is logged and not tried again, and the quest goes on.
fn enter_stage(world: &mut World, entity: Entity, stage: QuestStage) {
    let Some(progress) = world.get::<QuestProgress>(entity) else {
        return;
    };
    let (quest, module) = (progress.quest.clone(), progress.module.clone());
    let old = progress.next.clone();
    let declared = quest.stage(stage);

    let mut reactions = world.resource_mut::<Reactions>();
    for (_, cell) in old {
        reactions.remove(cell);
    }
    let next = declared
        .into_iter()
        .flat_map(|declared| &declared.next)
        .map(|next| {
            let when =
                Formula::in_module(module.clone(), next.when.index, next.when.source.as_str());
            (next.target, reactions.add(entity, when))
        })
        .collect();
    // Before the `on enter`, which may despawn the quest, taking the new cells with it.
    if let Some(mut progress) = world.get_mut::<QuestProgress>(entity) {
        progress.entered = stage;
        progress.next = next;
    }

    let Some(declared) = declared else {
        return;
    };
    debug!("Quest {} reached {}", quest.state.key, declared.name);
    if let Some(index) = declared.on_enter {
        let host = world.resource::<SagaHost>();
        match module.run_effect(world, host.get(), entity, index) {
            Ok(effects) => effects.apply(world),
            Err(err) => error!(
                "Quest {}: {}'s `on enter` failed: {err}",
                quest.state.key, declared.name
            ),
        }
    }
}
