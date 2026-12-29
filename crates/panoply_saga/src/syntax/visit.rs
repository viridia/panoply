//! A walk over an AST, for the passes that look for something in a tree without building from
//! it: which names head qualified names, whether a formula mentions a task's parameter.
//!
//! The walk visits every expression, declaration and goal node below its root, the root first,
//! and stops as soon as the visitor breaks. It is iterative, with a stack of its own, rather than
//! recursive: the parser's nesting limit (`check_nesting`) bounds how deep a tree goes, but a walk
//! that keeps no Rust frames per level never needs to rely on it.
//!
//! Every kind of node is listed in the `match` below, with no wildcard arm, so a new kind fails to
//! compile here until the walk knows its children.

use core::ops::ControlFlow;

use super::ast::{ASTAttribute, ASTDecl, ASTGoalNode, ASTNode, NodeKind};
use Visit::{Goal, Node};

/// What the walk visits: an expression or declaration, or a node of a goal tree, which has a type
/// of its own since its fields and children are not expressions.
#[derive(Clone, Copy)]
pub(crate) enum Visit<'a> {
    Node(&'a ASTNode<'a>),
    Goal(&'a ASTGoalNode<'a>),
}

/// Visits `root` and everything below it, in no particular order beyond the root coming first,
/// until `visit` breaks, and returns what it broke with.
///
/// What counts as below a node:
/// - an expression's operands, a block's statements and result, a call's callee and arguments;
/// - a declaration's parts: a function's parameter types, return type and body, a `let`'s type
///   and value, an aspect's attribute arguments, field types and defaults, interaction fields and
///   goal roots, a task's parameter types and defaults and its root, a quest's fields, members,
///   roles and settings, and its stages' fields, hooks and conditions;
/// - a goal node's field values and its children.
///
/// Imports are leaves: their paths are names, not expressions.
pub(crate) fn walk<'a, T>(
    root: &'a ASTNode<'a>,
    mut visit: impl FnMut(Visit<'a>) -> ControlFlow<T>,
) -> Option<T> {
    let mut pending: Vec<Visit<'a>> = vec![Node(root)];
    while let Some(next) = pending.pop() {
        if let ControlFlow::Break(found) = visit(next) {
            return Some(found);
        }
        let ast = match next {
            Visit::Node(ast) => ast,
            Visit::Goal(goal) => {
                pending.extend(goal.fields.iter().map(|field| Node(field.value)));
                pending.extend(goal.children.iter().map(|child| Goal(child)));
                continue;
            }
        };
        let mut push = |visit: Visit<'a>| pending.push(visit);
        match &ast.kind {
            NodeKind::Module(items) | NodeKind::ArrayLit(items) | NodeKind::QName(items) => {
                items.iter().for_each(|item| push(Node(item)));
            }
            NodeKind::Block(stmts, result) => {
                stmts.iter().for_each(|stmt| push(Node(stmt)));
                result.iter().for_each(|result| push(Node(result)));
            }
            NodeKind::Call(func, args) => {
                push(Node(func));
                args.iter().for_each(|arg| push(Node(arg)));
            }
            NodeKind::FieldName(base, _)
            | NodeKind::FieldIndex(base, _)
            | NodeKind::UnaryExpr { arg: base, .. }
            | NodeKind::ArrayType(base, _) => push(Node(base)),
            NodeKind::Cast { arg, typ } => {
                push(Node(arg));
                push(Node(typ));
            }
            NodeKind::Index(lhs, rhs)
            | NodeKind::BinaryExpr { lhs, rhs, .. }
            | NodeKind::Assign { lhs, rhs }
            | NodeKind::AssignOp { lhs, rhs, .. } => {
                push(Node(lhs));
                push(Node(rhs));
            }
            NodeKind::If {
                condition,
                then_block,
                else_block,
            } => {
                push(Node(condition));
                push(Node(then_block));
                else_block.iter().for_each(|block| push(Node(block)));
            }
            NodeKind::Decl(decl) => match decl {
                ASTDecl::Function {
                    params, ret, body, ..
                } => {
                    params.iter().for_each(|param| push(Node(param.typ)));
                    ret.iter().for_each(|ret| push(Node(ret)));
                    push(Node(body));
                }
                ASTDecl::Let { typ, value, .. } => {
                    typ.iter().for_each(|typ| push(Node(typ)));
                    value.iter().for_each(|value| push(Node(value)));
                }
                ASTDecl::Struct => {}
                ASTDecl::Aspect {
                    attrs,
                    fields,
                    interactions,
                    goals,
                    ..
                } => {
                    attrs
                        .iter()
                        .flat_map(|attr| attr.args.iter())
                        .for_each(|arg| push(Node(arg)));
                    for field in fields.iter() {
                        field
                            .attrs
                            .iter()
                            .flat_map(|attr| attr.args.iter())
                            .for_each(|arg| push(Node(arg)));
                        push(Node(field.typ));
                        field.default.iter().for_each(|default| push(Node(default)));
                    }
                    interactions
                        .iter()
                        .flat_map(|interaction| interaction.fields.iter())
                        .for_each(|field| push(Node(field.value)));
                    goals
                        .iter()
                        .flat_map(|roots| roots.iter())
                        .for_each(|root| push(Goal(root)));
                }
                ASTDecl::Task { params, root, .. } => {
                    for param in params.iter() {
                        push(Node(param.typ));
                        param.default.iter().for_each(|default| push(Node(default)));
                    }
                    push(Goal(root));
                }
                ASTDecl::Quest {
                    attrs,
                    fields,
                    members,
                    roles,
                    settings,
                    stages,
                    ..
                } => {
                    let attr_args = |attrs: &'a [&'a ASTAttribute<'a>]| {
                        attrs.iter().flat_map(|attr| attr.args.iter())
                    };
                    attr_args(attrs).for_each(|arg| push(Node(arg)));
                    fields.iter().for_each(|field| push(Node(field.value)));
                    members.iter().for_each(|member| push(Node(member.body)));
                    for role in roles.iter() {
                        push(Node(role.label));
                        role.fields.iter().for_each(|f| push(Node(f.value)));
                    }
                    settings
                        .iter()
                        .for_each(|setting| push(Node(setting.place)));
                    for stage in stages.iter() {
                        attr_args(stage.attrs).for_each(|arg| push(Node(arg)));
                        stage.fields.iter().for_each(|f| push(Node(f.value)));
                        stage.hooks.iter().for_each(|hook| push(Node(hook.body)));
                        stage.next.iter().for_each(|next| push(Node(next.when)));
                    }
                }
            },
            NodeKind::Empty
            | NodeKind::Import(..)
            | NodeKind::LitBool(_)
            | NodeKind::LitInt(..)
            | NodeKind::LitFloat(..)
            | NodeKind::LitString(_)
            | NodeKind::Ident(_) => {}
        }
    }
    None
}
