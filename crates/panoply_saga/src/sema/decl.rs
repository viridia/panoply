use std::any::TypeId;

use bevy::platform::collections::HashMap;
use smol_str::SmolStr;

use super::types::ExprType;
use crate::{quest::QuestStage, syntax::location::TokenLocation};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum DeclVisibility {
    Public,
    #[default]
    Private,
}

#[derive(Debug)]
pub struct Decl {
    pub location: TokenLocation,
    pub visibility: DeclVisibility,
    pub typ: ExprType,
    pub kind: DeclKind,
}

#[derive(Debug)]
pub enum DeclKind {
    Global {
        is_const: bool,
        /// Index of this variable in the host or module's variables table.
        index: usize,
    },
    Local {
        is_const: bool,
        /// Index of this variable in the local variables table.
        index: usize,
    },
    Param {
        /// Index of this variable in the current function's parameter list.
        index: usize,
    },
    Function {
        /// Index of this function in the host or module's functions table.
        index: usize,
        /// Whether only an effect may call it: a host command, or a module's `action`.
        effect_only: bool,
    },
    /// A function another module declares, imported by name.
    ImportedFunction {
        /// Index of its module in the importer's imports.
        import: usize,
        /// Index of the function in its module's functions.
        index: usize,
        effect_only: bool,
    },
    /// A task another module declares, imported by name.
    ImportedTask {
        import: usize,
    },
    /// An aspect another module declares, imported by name.
    ImportedAspect {
        import: usize,
    },
    NativeType {
        /// Index of this type in the host types table.
        id: TypeId,
    },
    TypeAlias,
    /// A field of the aspect whose member is being compiled, named bare: a field of that aspect
    /// on `self`.
    AspectField,
    /// A `derived` fact of the declaration whose member is being compiled, named bare, which
    /// calls its function. Its action is a [`DeclKind::Function`].
    Derived {
        /// Index of its function in the module's functions.
        index: usize,
    },
    /// A stage of the quest whose member is being compiled.
    Stage(QuestStage),
    /// A setting of the quest whose member is being compiled, its value its location's name.
    Setting(SmolStr),
}

/// Declaration for a function parameter
#[derive(Debug, PartialEq, Clone)]
pub struct FunctionParam {
    pub location: TokenLocation,
    pub name: SmolStr,
    pub typ: ExprType,

    /// Index of this param in the params table.
    pub index: usize,
}

pub type DeclTable = HashMap<SmolStr, Decl>;

/// What kind of scope this is.
#[derive(Debug, Clone, Copy)]
pub enum ScopeType {
    Host,
    Module,
    Param,
    /// The fields and members of the aspect or quest a function belongs to, and a quest's stages
    /// and settings.
    Aspect,
    Local,
}

#[derive(Debug)]
pub(crate) struct Scope<'parent, 'decls> {
    pub(crate) parent: Option<&'parent Scope<'parent, 'parent>>,
    pub(crate) decls: &'decls DeclTable,
    pub(crate) scope_type: ScopeType,
}

impl Scope<'_, '_> {
    pub fn lookup(&self, name: &str) -> Option<(ScopeType, &Decl)> {
        if let Some(decl) = self.decls.get(name) {
            return Some((self.scope_type, decl));
        }

        if let Some(parent) = self.parent {
            parent.lookup(name)
        } else {
            None
        }
    }
}
