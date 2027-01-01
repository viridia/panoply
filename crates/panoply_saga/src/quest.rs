//! Quests declared in SAGA ([saga.md](../../../docs/saga.md), Quests): what a `quest` compiles to.
//! What runs one is the `panoply_quests` crate.
//!
//! A quest is an entity of its own, whose state is one number, its stage. That state is a scripted
//! aspect's ([`QuestDecl::state`]), so reading it, writing it and noticing that it changed are
//! what they are for any aspect. The declaration is the quest's alone: the module does not list
//! it among its aspects, and no exemplar can name it.
//!
//! # Naming a quest from outside
//!
//! A formula in a dialogue names a quest's facts and actions through a namespace,
//! `quests.free_lunch.active`. Compiling it checks the names against the quest's declaration, and
//! keeps only the names ([`QuestCall`]). Running it finds the quest's entity by accessor in
//! [`RunningQuests`], and calls the function in the module that entity's [`QuestInstance`] holds,
//! with the entity as the owner. So the formula always runs the quest as last loaded, and never
//! writes a stage numbered by an older version of it.

use std::{collections::BTreeMap, sync::Arc};

use bevy::{
    ecs::{
        component::Component, entity::Entity, lifecycle::HookContext, resource::Resource,
        world::DeferredWorld,
    },
    log::warn,
    reflect::Reflect,
};
use smol_str::SmolStr;

use crate::{
    ScriptModule,
    scripted::{AspectDecl, FormulaDecl, MemberKind, ScriptedFields},
};

/// The namespace through which a formula names quests.
pub(crate) const NAMESPACE: &str = "quests";

/// A quest's stage: 0 before it starts, then its stages from 1, in the order it declares them.
/// Scripts see it as a type of its own, which compares only with the names of stages.
#[derive(Reflect, Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QuestStage(pub i32);

impl QuestStage {
    pub const UNSTARTED: Self = Self(0);

    /// The stage declared at `index`, from 0.
    pub(crate) fn declared(index: usize) -> Self {
        Self(index as i32 + 1)
    }
}

/// How a quest ends at a final stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuestOutcome {
    Completed,
    Failed,
}

/// A quest a `.saga` module declares (`quest FreeLunch { ... }`).
#[derive(Debug)]
pub struct QuestDecl {
    /// Its key and name, its one state field, [`QuestDecl::STAGE`], and its facts and actions,
    /// `unstarted`, `active`, `completed` and `failed` first.
    pub state: Arc<AspectDecl>,
    /// The name formulas and the [`QuestIndex`](crate::QuestIndex) know it by, from
    /// `#[accessor(...)]`.
    pub accessor: SmolStr,
    pub title: String,
    pub description: Option<String>,
    /// The parts instances play in it, in declaration order.
    pub roles: Vec<RoleDecl>,
    /// The places it names, in declaration order.
    pub settings: Vec<SettingDecl>,
    /// Its stages, in declaration order.
    pub stages: Vec<StageDecl>,
}

/// A part an actor plays in a quest (`role guard = actor("lunch-guard") { ... }`).
// TODO(PAN311): its presence and goals.
#[derive(Debug)]
pub struct RoleDecl {
    pub name: SmolStr,
    /// The label a precinct gives the actor.
    pub label: String,
    /// The dialogue sets it adds to the actor's own, each a `file#Heading` path.
    pub lines: Vec<String>,
}

/// A place in a quest (`setting armory = location("heron-creek-armory");`). In its formulas,
/// `armory` is the location's name, a string.
#[derive(Debug)]
pub struct SettingDecl {
    pub name: SmolStr,
    /// The name of a nav point, in `world.locations.json`.
    pub location: String,
}

/// One stage of a quest.
#[derive(Debug)]
pub struct StageDecl {
    pub name: SmolStr,
    /// Its own hint; [`QuestDecl::hint`] is what to show.
    pub hint: Option<String>,
    /// How the quest ends here, if this stage is final.
    pub outcome: Option<QuestOutcome>,
    /// The index of the function of its `on enter`, an effect.
    pub on_enter: Option<usize>,
    /// The stages it leads to, the first whose condition holds taken.
    pub next: Vec<TransitionDecl>,
}

/// A stage another leads to, and the condition that takes the quest there.
#[derive(Debug)]
pub struct TransitionDecl {
    pub target: QuestStage,
    pub when: FormulaDecl,
}

impl QuestDecl {
    /// The name of the state field that holds the stage.
    pub const STAGE: &str = "stage";

    /// The declaration of `stage`, or `None` while unstarted.
    pub fn stage(&self, stage: QuestStage) -> Option<&StageDecl> {
        let index = usize::try_from(stage.0).ok()?.checked_sub(1)?;
        self.stages.get(index)
    }

    /// The stage named `name`.
    pub fn stage_named(&self, name: &str) -> Option<QuestStage> {
        let index = self.stages.iter().position(|stage| stage.name == name)?;
        Some(QuestStage::declared(index))
    }

    /// What tells the player what to do at `stage`: its hint, or else the quest's description.
    pub fn hint(&self, stage: QuestStage) -> Option<&str> {
        self.stage(stage)?
            .hint
            .as_deref()
            .or(self.description.as_deref())
    }

    /// The quest's state at `stage`, to insert on its entity.
    pub fn state_at(&self, stage: QuestStage) -> Option<ScriptedFields> {
        ScriptedFields::new(self.state.clone(), true, vec![Box::new(stage)])
    }
}

/// A fact or action of a quest that a formula names through the `quests` namespace.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct QuestCall {
    /// The quest's accessor.
    pub(crate) quest: SmolStr,
    pub(crate) member: SmolStr,
    pub(crate) kind: MemberKind,
}

/// What a quest's entity runs: its declaration, and the module whose functions are its facts and
/// actions, held because the declaration refers to it only weakly. Inserting it is what makes the
/// quest one that formulas can name; an edit to the quest replaces it.
#[derive(Component, Debug, Clone)]
#[component(immutable, on_insert = add_running, on_discard = remove_running)]
pub struct QuestInstance {
    quest: Arc<QuestDecl>,
    module: Arc<ScriptModule>,
}

impl QuestInstance {
    /// `None` if the module that declares `quest` is gone.
    pub fn new(quest: Arc<QuestDecl>) -> Option<Self> {
        let module = quest.state.module()?;
        Some(Self { quest, module })
    }

    pub fn quest(&self) -> &Arc<QuestDecl> {
        &self.quest
    }

    pub fn module(&self) -> &Arc<ScriptModule> {
        &self.module
    }
}

/// The entity of each quest, by accessor, kept as [`QuestInstance`]s come and go.
#[derive(Resource, Default, Debug)]
pub struct RunningQuests(BTreeMap<SmolStr, Entity>);

impl RunningQuests {
    pub fn get(&self, accessor: &str) -> Option<Entity> {
        self.0.get(accessor).copied()
    }

    /// Each quest's accessor and entity, in order of accessor.
    pub fn iter(&self) -> impl Iterator<Item = (&str, Entity)> {
        self.0.iter().map(|(name, entity)| (name.as_str(), *entity))
    }
}

/// Records the entity under its quest's accessor. If another entity has it already, that one keeps
/// it, with a warning.
fn add_running(mut world: DeferredWorld, context: HookContext) {
    let Some(instance) = world.get::<QuestInstance>(context.entity) else {
        return;
    };
    let accessor = instance.quest.accessor.clone();
    let running = &mut world.resource_mut::<RunningQuests>().0;
    let first = *running.entry(accessor.clone()).or_insert(context.entity);
    if first != context.entity {
        warn!("Quest {accessor} already runs as {first}, so formulas do not reach the second");
    }
}

fn remove_running(mut world: DeferredWorld, context: HookContext) {
    let Some(instance) = world.get::<QuestInstance>(context.entity) else {
        return;
    };
    let accessor = instance.quest.accessor.clone();
    let running = &mut world.resource_mut::<RunningQuests>().0;
    if running.get(&accessor) == Some(&context.entity) {
        running.remove(&accessor);
    }
}
