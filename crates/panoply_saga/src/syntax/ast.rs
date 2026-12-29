use core::mem::needs_drop;

use super::{
    location::TokenLocation,
    oper::{BinaryOp, UnaryOp},
};
use crate::sema::decl::DeclVisibility;

/// AST node. Allocated in an arena that never runs destructors, so it owns nothing.
#[derive(Debug)]
pub(crate) struct ASTNode<'a> {
    pub(crate) location: TokenLocation,
    pub(crate) kind: NodeKind<'a>,
}

impl<'a> ASTNode<'a> {
    pub fn new(location: impl Into<TokenLocation>, kind: NodeKind<'a>) -> Self {
        Self {
            location: location.into(),
            kind,
        }
    }

    /// The name it is, if it is a bare one.
    pub fn ident(&self) -> Option<&'a str> {
        match self.kind {
            NodeKind::Ident(name) => Some(name),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum IntegerSuffix {
    Unsized,
    I32,
    I64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum FloatSuffix {
    F32,
    F64,
}

/// Content of an AST node.
#[derive(Debug)]
pub(crate) enum NodeKind<'a> {
    Module(&'a [&'a ASTNode<'a>]),
    Empty,
    /// `import a::b::{c, d};`, the module's path then the names imported from it; or
    /// `import a::b::c;`, the path alone, binding its last segment, which its uses decide is a
    /// module or a declaration of `a::b`.
    Import(&'a [&'a str], &'a [&'a str]),
    Decl(&'a ASTDecl<'a>),
    Block(&'a [&'a ASTNode<'a>], Option<&'a ASTNode<'a>>),
    LitBool(bool),
    LitInt(i64, IntegerSuffix),
    LitFloat(f64, FloatSuffix),
    LitString(&'a str),
    Ident(&'a str),
    QName(&'a [&'a ASTNode<'a>]),
    Call(&'a ASTNode<'a>, &'a [&'a ASTNode<'a>]),
    FieldName(&'a ASTNode<'a>, &'a str),
    /// A tuple's or tuple struct's field: `v.0`.
    FieldIndex(&'a ASTNode<'a>, usize),
    /// `[a, b, c]`.
    ArrayLit(&'a [&'a ASTNode<'a>]),
    /// `a[i]`.
    Index(&'a ASTNode<'a>, &'a ASTNode<'a>),
    Cast {
        arg: &'a ASTNode<'a>,
        typ: &'a ASTNode<'a>,
    },
    UnaryExpr {
        op: UnaryOp,
        arg: &'a ASTNode<'a>,
    },
    BinaryExpr {
        op: BinaryOp,
        lhs: &'a ASTNode<'a>,
        rhs: &'a ASTNode<'a>,
    },
    Assign {
        lhs: &'a ASTNode<'a>,
        rhs: &'a ASTNode<'a>,
    },
    AssignOp {
        op: BinaryOp,
        lhs: &'a ASTNode<'a>,
        rhs: &'a ASTNode<'a>,
    },
    /// `[T; N]`, or `[T]` with no length.
    ArrayType(&'a ASTNode<'a>, Option<usize>),
    If {
        condition: &'a ASTNode<'a>,
        then_block: &'a ASTNode<'a>,
        else_block: Option<&'a ASTNode<'a>>,
    },
}

/// Content of an AST declaration.
#[derive(Debug)]
pub(crate) enum ASTDecl<'a> {
    /// `fn name(param: Type) -> Type { ... }`, or `action name(param: Type) { ... }`, a function
    /// that has effects.
    Function {
        name: &'a str,
        visibility: DeclVisibility,
        is_action: bool,
        params: &'a [&'a ASTFunctionParam<'a>],
        ret: Option<&'a ASTNode<'a>>,
        body: &'a ASTNode<'a>,
    },
    Let {
        name: &'a str,
        visibility: DeclVisibility,
        is_const: bool,
        typ: Option<&'a ASTNode<'a>>,
        value: Option<&'a ASTNode<'a>>,
    },
    // TODO(X87): the name and fields, once script-declared structs compile.
    Struct,
    /// `#[attr] aspect Name for Kind, Kind { field: Type = default, state field: Type }`, with
    /// its interactions among the fields.
    Aspect {
        attrs: &'a [&'a ASTAttribute<'a>],
        name: &'a str,
        kinds: &'a [&'a str],
        fields: &'a [&'a ASTAspectField<'a>],
        interactions: &'a [&'a ASTInteraction<'a>],
        /// Its `goals { ... }` block, the roots of the trees it declares, if it has one.
        goals: Option<&'a [&'a ASTGoalNode<'a>]>,
    },
    /// `task Name(param: Type, param: Type = default) { node }`: a goal subtree that packages and
    /// other tasks use with arguments.
    Task {
        name: &'a str,
        visibility: DeclVisibility,
        params: &'a [&'a ASTTaskParam<'a>],
        root: &'a ASTGoalNode<'a>,
    },
    /// `#[attr] quest Name { title: "...", members, stages { ... } }`.
    Quest {
        attrs: &'a [&'a ASTAttribute<'a>],
        name: &'a str,
        /// Its title and description.
        fields: &'a [&'a ASTInteractionField<'a>],
        members: &'a [&'a ASTMember<'a>],
        roles: &'a [&'a ASTRole<'a>],
        settings: &'a [&'a ASTSetting<'a>],
        stages: &'a [&'a ASTStage<'a>],
    },
}

/// What kind of member a declaration with state has, and so the keyword it is written with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ASTMemberKind {
    /// `derived name = expression;`, a formula over the state.
    Derived,
    /// `action name { ... }`, an effect others may ask for.
    Action,
    /// `on name { ... }`, an effect the engine runs.
    Hook,
}

/// A member of a declaration with state.
#[derive(Debug)]
pub(crate) struct ASTMember<'a> {
    pub(crate) location: TokenLocation,
    pub(crate) kind: ASTMemberKind,
    pub(crate) name: &'a str,
    pub(crate) body: &'a ASTNode<'a>,
}

/// A part an instance plays in a quest: `role name = kind("label") { field: value, ... }`.
#[derive(Debug)]
pub(crate) struct ASTRole<'a> {
    pub(crate) location: TokenLocation,
    pub(crate) name: &'a str,
    /// What kind of instance plays it, as `actor`.
    pub(crate) kind: &'a str,
    pub(crate) label: &'a ASTNode<'a>,
    pub(crate) fields: &'a [&'a ASTInteractionField<'a>],
}

/// A place in a quest: `setting name = kind("place");`.
#[derive(Debug)]
pub(crate) struct ASTSetting<'a> {
    pub(crate) location: TokenLocation,
    pub(crate) name: &'a str,
    /// What kind of place it is, as `location`.
    pub(crate) kind: &'a str,
    pub(crate) place: &'a ASTNode<'a>,
}

/// A quest's stage: `#[attr] Name { hint: "...", next: Stage when condition, on enter { ... } }`.
#[derive(Debug)]
pub(crate) struct ASTStage<'a> {
    pub(crate) location: TokenLocation,
    pub(crate) attrs: &'a [&'a ASTAttribute<'a>],
    pub(crate) name: &'a str,
    /// Its hint.
    pub(crate) fields: &'a [&'a ASTInteractionField<'a>],
    pub(crate) hooks: &'a [&'a ASTMember<'a>],
    pub(crate) next: &'a [&'a ASTTransition<'a>],
}

/// A stage a quest's stage leads to, and when: `next: Stage when condition`.
#[derive(Debug)]
pub(crate) struct ASTTransition<'a> {
    pub(crate) location: TokenLocation,
    pub(crate) target: &'a str,
    pub(crate) when: &'a ASTNode<'a>,
}

/// A node of a goal tree: `Type { field: value, ... } [ child, ... ]`, the type a goal type or a
/// task, which may be an imported module's: `work::Chop`.
#[derive(Debug)]
pub(crate) struct ASTGoalNode<'a> {
    pub(crate) location: TokenLocation,
    /// The imported module the type is named through, if any.
    pub(crate) namespace: Option<&'a str>,
    pub(crate) type_name: &'a str,
    pub(crate) fields: &'a [&'a ASTInteractionField<'a>],
    pub(crate) children: &'a [&'a ASTGoalNode<'a>],
}

/// A task's parameter: `name: Type`, or `name: Type = default`.
#[derive(Debug)]
pub(crate) struct ASTTaskParam<'a> {
    pub(crate) location: TokenLocation,
    pub(crate) name: &'a str,
    pub(crate) typ: &'a ASTNode<'a>,
    pub(crate) default: Option<&'a ASTNode<'a>>,
}

/// `interaction name { field: value, ... }` in an aspect: a struct literal of the interaction
/// type the host registers.
#[derive(Debug)]
pub(crate) struct ASTInteraction<'a> {
    pub(crate) location: TokenLocation,
    pub(crate) name: &'a str,
    pub(crate) fields: &'a [&'a ASTInteractionField<'a>],
}

/// One field of an interaction, a goal node, a quest or a stage: its name and the expression or
/// block giving its value.
#[derive(Debug)]
pub(crate) struct ASTInteractionField<'a> {
    pub(crate) location: TokenLocation,
    pub(crate) name: &'a str,
    pub(crate) value: &'a ASTNode<'a>,
}

/// `#[name]` or `#[name(arg, ...)]`, before a declaration.
#[derive(Debug)]
pub(crate) struct ASTAttribute<'a> {
    pub(crate) location: TokenLocation,
    pub(crate) name: &'a str,
    pub(crate) args: &'a [&'a ASTNode<'a>],
}

/// A field of an aspect declaration.
#[derive(Debug)]
pub(crate) struct ASTAspectField<'a> {
    pub(crate) location: TokenLocation,
    pub(crate) attrs: &'a [&'a ASTAttribute<'a>],
    pub(crate) name: &'a str,
    /// Whether it is `state`, which play changes, rather than config.
    pub(crate) is_state: bool,
    pub(crate) typ: &'a ASTNode<'a>,
    pub(crate) default: Option<&'a ASTNode<'a>>,
}

/// AST for a function parameter declaration
#[derive(Debug)]
pub(crate) struct ASTFunctionParam<'a> {
    pub(crate) location: TokenLocation,
    pub(crate) name: &'a str,
    pub(crate) typ: &'a ASTNode<'a>,
}

const _: () = assert!(!needs_drop::<ASTNode<'static>>());
const _: () = assert!(!needs_drop::<ASTDecl<'static>>());
const _: () = assert!(!needs_drop::<ASTFunctionParam<'static>>());
const _: () = assert!(!needs_drop::<ASTAttribute<'static>>());
const _: () = assert!(!needs_drop::<ASTAspectField<'static>>());
const _: () = assert!(!needs_drop::<ASTInteraction<'static>>());
const _: () = assert!(!needs_drop::<ASTInteractionField<'static>>());
const _: () = assert!(!needs_drop::<ASTGoalNode<'static>>());
const _: () = assert!(!needs_drop::<ASTTaskParam<'static>>());
const _: () = assert!(!needs_drop::<ASTMember<'static>>());
const _: () = assert!(!needs_drop::<ASTStage<'static>>());
const _: () = assert!(!needs_drop::<ASTTransition<'static>>());
