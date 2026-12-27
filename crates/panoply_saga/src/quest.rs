//! Quests declared in SAGA ([saga.md](../../../docs/saga.md), Quests): what a `quest` compiles to.
//! What runs one is the `panoply_quests` crate.
//!
//! A quest is an entity of its own, whose state is one number, its stage. That state is a scripted
//! aspect's ([`QuestDecl::state`]), so reading it, writing it and noticing that it changed are
//! what they are for any aspect. The declaration is the quest's alone: the module does not list
//! it among its aspects, and no exemplar can name it.

use std::sync::Arc;

use bevy::reflect::Reflect;
use smol_str::SmolStr;

use crate::scripted::{AspectDecl, FormulaDecl, ScriptedFields};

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
    /// Its key, name and accessor, its one state field, [`QuestDecl::STAGE`], and its facts and
    /// actions, `unstarted`, `active`, `completed` and `failed` first.
    pub state: Arc<AspectDecl>,
    pub title: String,
    pub description: Option<String>,
    /// Its stages, in declaration order.
    pub stages: Vec<StageDecl>,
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
