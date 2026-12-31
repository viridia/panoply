//! SAGA, Panoply's scripting language: a compiler from source to bytecode, and the VM that
//! runs it against the world.
//!
//! # Terms
//!
//! - **Module:** a compiled `.saga` file, its functions and the aspects it declares.
//! - **Formula:** a module compiled from one expression embedded in an asset, such as an
//!   animation's `when`. It reads the world and returns a value; it never writes. See
//!   [`embed`].
//! - **Host:** what Panoply offers scripts ([`HostState`]): types, functions, global properties
//!   such as `self`, and components read through **accessors** (`self.lock` reads `LockState`).
//!   Plugins register them while the app builds.
//! - **Owner:** the entity a formula runs on, `self` in its source.
//! - **Slot:** one value on the VM's stack ([`StackValue`]): a primitive, an entity, or an index
//!   into the evaluation's strings and reflected values. A struct such as `Vec3` is flattened
//!   into consecutive slots, one per field. Natives read their arguments and write their results
//!   through [`FromSlots`] and [`ToSlots`].
//! - **Native:** a function written in Rust that scripts call.
//! - **Tracking scope:** the list of components and resources one evaluation read
//!   ([`TrackingScope`]). It is how a reactive formula knows when to run again.
//! - **Cell:** a formula kept alive on an owner, holding its last value, what it read, and its
//!   memos ([`reactive`]). The reaction pass runs a cell again only when something it read has
//!   changed, and a cell's value counts as changed only when it differs from the last.
//! - **Memo:** a native that keeps state between evaluations and computes its value with its
//!   own tracking scope. `proximity(a, b, enter, leave)` reads two transforms that change every
//!   frame, but returns a boolean that rarely does, so the formula calling it runs again only
//!   when that boolean flips. A memo lives in its cell, one per call site: the same call in two
//!   places computes twice, as does one inside a function called from two. It outlives its cell's evaluations, since its state (`proximity`'s
//!   last value) must, so a call compares its arguments with the last call's: the same, and the
//!   memo's current value is returned; different, and it computes anew. Like a cell, a memo
//!   compares only its own output; what reads it trusts that.
//! - **Reaction pass:** the system that, once a frame, brings every cell up to date
//!   ([`reactive::run_reactions`]).
//! - **Interaction:** what a player can do to an entity, declared in a scripted aspect as a
//!   struct literal of the interaction type the host registers. Its fields are constants, such
//!   as a caption, formulas, such as a `when`, and effects.
//! - **Effect:** a function that may write as well as read: an interaction's `perform`. It
//!   writes its own aspect's state, and its writes go to an **effect buffer**
//!   ([`EffectBuffer`]), applied once it returns, so its reads see the world as it was.
//! - **Action:** a function of a module that has effects, declared `action` where a `fn` is a pure
//!   function. Only an effect or another action may call it, and its writes go to its caller's
//!   effect buffer.
//! - **Quest:** a sequence of stages a module declares, its state one of them ([`quest`]).
//! - **Member:** a function that belongs to a declaration with state and names its fields bare: a
//!   fact (`derived`), an action, or a hook (`on`), which the engine runs.

pub mod asset;
mod codegen;
pub mod compiler;
pub mod effect;
pub mod embed;
pub mod host;
pub mod natives;
mod plugin;
pub mod quest;
mod quest_index;
pub mod reactive;
mod run_action;
pub mod scripted;
mod sema;
mod syntax;
pub mod tracking;
pub mod vm;

pub use asset::{LoadContextResolver, ScriptModuleAsset, ScriptModuleLoader};
pub use codegen::instr::disassemble;
pub use compiler::{
    CompilationError, ModuleResolver, NoImports, compile_effect, compile_formula, compile_module,
    format_error, format_span,
};
pub use effect::EffectBuffer;
pub use embed::{Formula, FormulaQueue, FormulaRef, ReflectFormula, set_goal_formula};
pub use host::{
    AttributeBuild, FieldKind, GOAL_NODE_FIELDS, HostAttribute, HostGoal, HostState,
    InteractionField, Required,
};
pub use plugin::{SagaHost, SagaHostBuilder, SagaPlugin};
pub use quest_index::{QuestIndex, QuestIndexError};
pub use reactive::{CellId, NativeMemo, ReactionPass, ReactionReads, Reactions};
pub use run_action::RunAction;
pub use sema::types::{ExprType, HostParam};
pub use syntax::location::TokenLocation;
pub use tracking::TrackingScope;
pub use vm::{FromSlots, InvocationContext, ScriptVm, SlotStore, StackValue, ToSlots, VMError};

use std::{any::TypeId, sync::Arc};

use bevy::platform::collections::HashMap;
use quest::{QuestCall, QuestDecl};
use scripted::AspectDecl;
use sema::decl::{DeclKind, DeclTable, DeclVisibility};
use smol_str::SmolStr;

/// The output of a compilation, either a module or a formula.
/// - a "module" is a standalone asset containing declarations (functions and variables)
/// - a "formula" is a module that is intended to be embedded within another asset. It's similar
///   to a module, however it can have executable statements at the root level which are compiled
///   into a special ".default" function that takes no arguments.
#[derive(Default, Debug)]
pub struct ScriptModule {
    /// Name of the asset or file containing the source of this module.
    pub path: String,

    /// The module's source, which a module importing one of its tasks parses again, since a task
    /// is expanded where it is used.
    // TODO(PAN210): tasks compiled once, as templates.
    pub(crate) source: Arc<str>,

    /// Top-level declarations in this module, and the names it imports.
    pub(crate) module_decls: DeclTable,

    /// The tasks the module declares, by name, and whether each is `pub`.
    pub(crate) tasks: Vec<(SmolStr, DeclVisibility)>,

    /// The modules it imports, compiled, which its imported names and namespaces index.
    pub(crate) imports: Vec<Arc<ScriptModule>>,

    /// The modules it imports as namespaces (`import a::b;` used as `b::f`), by name.
    pub(crate) namespaces: HashMap<SmolStr, usize>,

    /// The aspects it imports: by name, and each of a namespace's.
    pub(crate) imported_aspects: Vec<Arc<AspectDecl>>,

    /// The aspects it declares, then those it imports, which its aspects' requirements name.
    pub(crate) required_decls: Vec<Arc<AspectDecl>>,

    /// Compiled functions, including both top-level and nested.
    pub(crate) functions: Vec<CompiledFunction>,

    /// The components read from `self` through accessors (`self.lock`), once each.
    pub(crate) self_components: Vec<TypeId>,

    /// The aspects the module declares.
    pub(crate) aspects: Vec<Arc<AspectDecl>>,

    /// The quests the module declares.
    pub(crate) quests: Vec<Arc<QuestDecl>>,

    /// The quests' facts and actions the module's code names, which `call quest` names by index.
    pub(crate) quest_calls: Vec<QuestCall>,

    /// The scripted aspects the module's code reads, which `load scripted` names by index.
    pub(crate) scripted_reads: Vec<Arc<AspectDecl>>,

    /// The scripted aspects read from `self`, once each.
    pub(crate) self_aspects: Vec<Arc<AspectDecl>>,

    /// The aspects left out of [`Self::aspects`] by an error in their goal trees or a task they
    /// use, by name, which fails them alone (D108).
    pub(crate) disabled: Vec<(SmolStr, CompilationError)>,
}

impl ScriptModule {
    /// The name of the default export.
    pub const DEFAULT: &str = ".default";

    /// The components the module reads from `self` through accessors, which the entity it runs
    /// on must have. A read through a local (`let s = self; s.lock`) is not listed.
    pub fn self_components(&self) -> &[TypeId] {
        &self.self_components
    }

    /// The scripted aspects the module reads from `self`, which the entity it runs on must
    /// have, as [`Self::self_components`] lists native ones.
    pub fn self_aspects(&self) -> &[Arc<AspectDecl>] {
        &self.self_aspects
    }

    /// The aspects the module declares.
    pub fn aspects(&self) -> &[Arc<AspectDecl>] {
        &self.aspects
    }

    /// The quests the module declares.
    pub fn quests(&self) -> &[Arc<QuestDecl>] {
        &self.quests
    }

    /// The quest the module declares under the accessor `accessor`.
    pub fn quest(&self, accessor: &str) -> Option<&Arc<QuestDecl>> {
        self.quests.iter().find(|quest| quest.accessor == accessor)
    }

    /// The aspects it declares, then those it imports: what an aspect of the module may require
    /// by name, and so where a required aspect's declaration is found.
    pub fn required_decls(&self) -> &[Arc<AspectDecl>] {
        &self.required_decls
    }

    /// The aspects an error in their goal trees left out, by name, with the error.
    pub fn disabled_aspects(&self) -> &[(SmolStr, CompilationError)] {
        &self.disabled
    }

    /// The module, shared, with each aspect and quest it declares pointing back to it, so that
    /// an aspect's interactions and a quest's members can run its functions.
    pub fn share(self) -> Arc<Self> {
        let module = Arc::new(self);
        let quests = module.quests.iter().map(|quest| &quest.state);
        for aspect in module.aspects.iter().chain(quests) {
            // A declaration belongs to one module, which is shared once.
            let _ = aspect.module.set(Arc::downgrade(&module));
        }
        module
    }

    /// The index of the function `name` declares.
    pub(crate) fn function_index(&self, name: &str) -> Option<usize> {
        match self.module_decls.get(name)?.kind {
            DeclKind::Function { index, .. } => Some(index),
            _ => None,
        }
    }

    /// The index of the `pub` action `name` declares.
    pub(crate) fn action_index(&self, name: &str) -> Option<usize> {
        let decl = self.module_decls.get(name)?;
        match decl.kind {
            DeclKind::Function {
                index,
                effect_only: true,
            } if decl.visibility == DeclVisibility::Public => Some(index),
            _ => None,
        }
    }

    /// The code of each function, disassembled, for debugging.
    pub fn disassemble(&self) -> String {
        self.functions
            .iter()
            .enumerate()
            .map(|(index, f)| format!("fn {index}:\n{}", disassemble(&f.code)))
            .collect()
    }
}

/// A function's bytecode and frame, counted in slots.
#[derive(Default, Debug)]
pub(crate) struct CompiledFunction {
    pub(crate) code: Vec<u8>,
    pub(crate) num_params: usize,
    pub(crate) num_locals: usize,
}
