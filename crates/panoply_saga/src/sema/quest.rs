//! Quest declarations: from their AST to the [`QuestDecl`]s a module exports.

use std::sync::{Arc, OnceLock};

use bevy::reflect::{Typed, attributes::CustomAttributes};
use bumpalo::Bump;

use super::{
    aspect::{MemberFn, accessor, aspect_key, attributes, literal, member_scope},
    build::ModuleExprs,
    decl::{Decl, DeclKind, DeclVisibility},
    types::ExprType,
};
use crate::{
    ScriptModule,
    compiler::CompilationError,
    quest::{
        QuestDecl, QuestOutcome, QuestStage, RoleDecl, SettingDecl, StageDecl, TransitionDecl,
    },
    scripted::{AspectDecl, AspectField, FormulaDecl, MemberDecl, MemberKind},
    syntax::{
        ast::{
            ASTAttribute, ASTDecl, ASTInteractionField, ASTMember, ASTMemberKind, ASTNode, ASTRole,
            ASTSetting, ASTStage, NodeKind,
        },
        location::TokenLocation,
        oper::BinaryOp,
    },
};

/// Declares the module's quests, in order, and returns the functions of their facts, actions,
/// hooks and conditions. `arena` holds the module's AST, which the built-in facts join.
pub(crate) fn build_quests<'a>(
    module: &mut ScriptModule,
    exprs: &mut ModuleExprs,
    ast_decls: &[&'a ASTNode<'a>],
    arena: &'a Bump,
) -> Result<Vec<MemberFn<'a>>, CompilationError> {
    let mut functions = Vec::new();
    for ast_decl in ast_decls {
        let NodeKind::Decl(ASTDecl::Quest {
            attrs,
            name,
            fields,
            members,
            roles,
            settings,
            stages,
        }) = &ast_decl.kind
        else {
            continue;
        };
        let namesakes = ast_decls.iter().filter(|other| {
            matches!(
                &other.kind,
                NodeKind::Decl(ASTDecl::Quest { name: other, .. } | ASTDecl::Aspect { name: other, .. })
                    if other == name
            )
        });
        if namesakes.count() > 1
            || module.module_decls.contains_key(*name)
            || module.tasks.iter().any(|(task, _)| task == name)
        {
            return Err(CompilationError::NameRedefinition(
                ast_decl.location,
                name.to_string(),
            ));
        }
        let [title, description] = texts("A quest", fields, ["title", "description"])?;
        let missing = |what: &str| {
            CompilationError::MissingArgument(ast_decl.location, (*name).into(), what.into())
        };
        let title = title.ok_or_else(|| missing("title"))?;
        // Any attribute but these is an error.
        attributes(&[], attrs, &["accessor"])?;
        let accessor = accessor(attrs)?.ok_or_else(|| missing("#[accessor(name)]"))?;
        if module.quest(&accessor).is_some() {
            return Err(CompilationError::NameRedefinition(
                ast_decl.location,
                accessor.into(),
            ));
        }
        check_names(members, roles, settings, stages)?;
        let roles = roles
            .iter()
            .map(|role| role_decl(role))
            .collect::<Result<Vec<_>, _>>()?;
        let ast_settings = *settings;
        let settings = ast_settings
            .iter()
            .map(|setting| setting_decl(setting))
            .collect::<Result<Vec<_>, _>>()?;

        let outcomes = stages
            .iter()
            .map(|stage| outcome(stage))
            .collect::<Result<Vec<_>, _>>()?;
        let Some(first) = stages.first() else {
            return Err(CompilationError::Expected(
                ast_decl.location,
                "at least one stage".into(),
            ));
        };
        let mut quest = QuestBuilder {
            exprs,
            functions: Vec::new(),
        };

        // The facts come first, so that a function may use the facts of lower index than its own:
        // a fact those declared above it, and everything else all of them.
        let finals: Vec<_> = stages
            .iter()
            .zip(&outcomes)
            .filter_map(|(stage, outcome)| Some((stage.name, (*outcome)?)))
            .collect();
        let mut member_decls = Vec::new();
        for (fact, body) in built_in_facts(arena, ast_decl.location, first.name, &finals) {
            member_decls.push(MemberDecl {
                name: fact.into(),
                kind: MemberKind::Derived,
                index: quest.formula(body),
            });
        }
        for member in of_kind(members, ASTMemberKind::Derived) {
            member_decls.push(MemberDecl {
                name: member.name.into(),
                kind: MemberKind::Derived,
                index: quest.formula(member.body),
            });
        }
        for member in of_kind(members, ASTMemberKind::Action) {
            member_decls.push(MemberDecl {
                name: member.name.into(),
                kind: MemberKind::Action,
                index: quest.effect(member.body),
            });
        }

        let mut stage_decls = Vec::with_capacity(stages.len());
        for (stage, outcome) in stages.iter().zip(outcomes) {
            let [hint] = texts("A stage", stage.fields, ["hint"])?;
            if hint.is_none() && description.is_none() {
                return Err(CompilationError::MissingHint(
                    stage.location,
                    stage.name.into(),
                ));
            }
            let mut on_enter = None;
            for hook in stage.hooks {
                // TODO(PAN104d): the host's table of hooks.
                if hook.name != "enter" {
                    return Err(CompilationError::UnknownHook(
                        hook.location,
                        hook.name.into(),
                    ));
                }
                if on_enter.is_some() {
                    return Err(CompilationError::NameRedefinition(
                        hook.location,
                        "on enter".into(),
                    ));
                }
                on_enter = Some(quest.effect(hook.body));
            }
            if let (Some(_), Some(next)) = (outcome, stage.next.first()) {
                return Err(CompilationError::FinalStageLeads(
                    next.location,
                    stage.name.into(),
                ));
            }
            let mut next = Vec::with_capacity(stage.next.len());
            for transition in stage.next {
                let target = stages
                    .iter()
                    .position(|stage| stage.name == transition.target)
                    .ok_or_else(|| {
                        CompilationError::UnknownStage(
                            transition.location,
                            transition.target.into(),
                        )
                    })?;
                let span = transition.when.location;
                next.push(TransitionDecl {
                    target: QuestStage::declared(target),
                    when: FormulaDecl {
                        index: quest.formula(transition.when),
                        source: module
                            .source
                            .get(span.start()..span.end())
                            .unwrap_or_default()
                            .into(),
                    },
                });
            }
            stage_decls.push(StageDecl {
                name: stage.name.into(),
                hint,
                outcome,
                on_enter,
                next,
            });
        }

        let reserved = quest.functions;
        let state = Arc::new(AspectDecl {
            key: aspect_key(&module.path, name),
            name: (*name).into(),
            // The quest's own names it from outside; no entity has it to read as an aspect.
            accessor: None,
            kinds: Vec::new(),
            attributes: CustomAttributes::default(),
            requires: Vec::new(),
            fields: vec![AspectField {
                name: QuestDecl::STAGE.into(),
                is_state: true,
                info: QuestStage::type_info(),
                default: None,
                attributes: CustomAttributes::default(),
            }],
            interactions: Vec::new(),
            members: member_decls,
            goals: Vec::new(),
            module: OnceLock::new(),
        });
        let mut scope = member_scope(&state);
        for (index, stage) in stages.iter().enumerate() {
            scope.insert(
                stage.name.into(),
                Decl {
                    location: stage.location,
                    visibility: DeclVisibility::Private,
                    typ: ExprType::Stage,
                    kind: DeclKind::Stage(QuestStage::declared(index)),
                },
            );
        }
        for (setting, ast) in settings.iter().zip(ast_settings) {
            scope.insert(
                setting.name.clone(),
                Decl {
                    location: ast.location,
                    visibility: DeclVisibility::Private,
                    typ: ExprType::String,
                    kind: DeclKind::Setting(setting.location.as_str().into()),
                },
            );
        }
        let scope = Arc::new(scope);
        functions.extend(reserved.into_iter().map(|(index, value, effect)| MemberFn {
            aspect: state.clone(),
            scope: scope.clone(),
            index,
            value,
            ret: if effect {
                ExprType::Void
            } else {
                ExprType::Boolean
            },
            effect,
            goal: false,
            quest: true,
        }));
        module.quests.push(Arc::new(QuestDecl {
            state,
            accessor,
            title,
            description,
            roles,
            settings,
            stages: stage_decls,
        }));
    }
    Ok(functions)
}

/// Reserves the functions of one quest.
struct QuestBuilder<'x, 'e, 'a> {
    exprs: &'x mut ModuleExprs<'e>,
    /// Each function's index in the module, its body, and whether it is an effect.
    functions: Vec<(usize, &'a ASTNode<'a>, bool)>,
}

impl<'a> QuestBuilder<'_, '_, 'a> {
    fn formula(&mut self, body: &'a ASTNode<'a>) -> usize {
        self.reserve(body, false)
    }

    fn effect(&mut self, body: &'a ASTNode<'a>) -> usize {
        self.reserve(body, true)
    }

    fn reserve(&mut self, body: &'a ASTNode<'a>, effect: bool) -> usize {
        let index = self.exprs.reserve();
        self.functions.push((index, body, effect));
        index
    }
}

fn of_kind<'a>(
    members: &'a [&'a ASTMember<'a>],
    kind: ASTMemberKind,
) -> impl Iterator<Item = &'a ASTMember<'a>> {
    members
        .iter()
        .copied()
        .filter(move |member| member.kind == kind)
}

/// The names every quest's formulas have: its state field and its built-in facts.
const BUILT_IN: [&str; 5] = [
    QuestDecl::STAGE,
    "unstarted",
    "active",
    "completed",
    "failed",
];

/// Refuses a name that two of a quest's members, roles, settings and stages share, or one of
/// [`BUILT_IN`], since they are all names of the quest's one scope; and a hook, which only a stage
/// has.
fn check_names(
    members: &[&ASTMember],
    roles: &[&ASTRole],
    settings: &[&ASTSetting],
    stages: &[&ASTStage],
) -> Result<(), CompilationError> {
    if let Some(hook) = members.iter().find(|m| m.kind == ASTMemberKind::Hook) {
        return Err(CompilationError::UnknownHook(
            hook.location,
            hook.name.into(),
        ));
    }
    let mut names = BUILT_IN.to_vec();
    let declared = members
        .iter()
        .map(|member| (member.location, member.name))
        .chain(roles.iter().map(|role| (role.location, role.name)))
        .chain(settings.iter().map(|s| (s.location, s.name)))
        .chain(stages.iter().map(|stage| (stage.location, stage.name)));
    for (location, name) in declared {
        if names.contains(&name) {
            return Err(CompilationError::NameRedefinition(location, name.into()));
        }
        names.push(name);
    }
    Ok(())
}

/// A role's declaration. Only an actor plays one, and lines are all it adds.
fn role_decl(role: &ASTRole) -> Result<RoleDecl, CompilationError> {
    let expected = |what: &str| CompilationError::Expected(role.location, what.into());
    let NodeKind::LitString(label) = &role.label.kind else {
        return Err(expected("a role as actor(\"label\")"));
    };
    if role.kind != "actor" {
        return Err(expected("a role as actor(\"label\")"));
    }
    let mut lines = None;
    for field in role.fields {
        if field.name != "lines" {
            return Err(CompilationError::UnknownDeclField(
                field.location,
                "A role",
                field.name.into(),
            ));
        }
        if lines.is_some() {
            return Err(CompilationError::NameRedefinition(
                field.location,
                field.name.into(),
            ));
        }
        let sets = match &field.value.kind {
            NodeKind::ArrayLit(sets) => sets
                .iter()
                .map(|set| match &set.kind {
                    NodeKind::LitString(set) => Some(set.to_string()),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>(),
            _ => None,
        };
        lines = Some(sets.ok_or_else(|| {
            CompilationError::Expected(
                field.value.location,
                "a list of dialogue sets, each a string".into(),
            )
        })?);
    }
    Ok(RoleDecl {
        name: role.name.into(),
        label: label.to_string(),
        lines: lines.ok_or_else(|| {
            CompilationError::MissingArgument(role.location, role.name.into(), "lines".into())
        })?,
    })
}

/// A setting's declaration. Only a location is one.
fn setting_decl(setting: &ASTSetting) -> Result<SettingDecl, CompilationError> {
    match &setting.place.kind {
        NodeKind::LitString(location) if setting.kind == "location" => Ok(SettingDecl {
            name: setting.name.into(),
            location: location.to_string(),
        }),
        _ => Err(CompilationError::Expected(
            setting.location,
            "a setting as location(\"name\")".into(),
        )),
    }
}

/// The string `fields` give each of `names`. Any other field is an error, which calls what has
/// them `owner`.
fn texts<const N: usize>(
    owner: &'static str,
    fields: &[&ASTInteractionField],
    names: [&str; N],
) -> Result<[Option<String>; N], CompilationError> {
    let mut texts = [const { None }; N];
    for field in fields {
        let Some(index) = names.iter().position(|name| *name == field.name) else {
            return Err(CompilationError::UnknownDeclField(
                field.location,
                owner,
                field.name.into(),
            ));
        };
        if texts[index].is_some() {
            return Err(CompilationError::NameRedefinition(
                field.location,
                field.name.into(),
            ));
        }
        let text = literal(field.value, &ExprType::String)
            .and_then(|value| value.downcast::<String>().ok())
            .ok_or_else(|| {
                CompilationError::NotALiteral(
                    field.value.location,
                    field.name.into(),
                    ExprType::String,
                )
            })?;
        texts[index] = Some(*text);
    }
    Ok(texts)
}

/// How `stage` ends the quest, from `#[complete]` or `#[fail]`.
fn outcome(stage: &ASTStage) -> Result<Option<QuestOutcome>, CompilationError> {
    let of = |attr: &ASTAttribute| match (attr.name, attr.args) {
        ("complete", []) => Ok(QuestOutcome::Completed),
        ("fail", []) => Ok(QuestOutcome::Failed),
        ("complete" | "fail", _) => Err(CompilationError::Expected(
            attr.location,
            format!("#[{}]", attr.name).into(),
        )),
        _ => Err(CompilationError::UnknownAttribute(
            attr.location,
            attr.name.into(),
        )),
    };
    match stage.attrs {
        [] => Ok(None),
        [attr] => of(attr).map(Some),
        [first, second, ..] => {
            of(first)?;
            of(second)?;
            Err(CompilationError::Expected(
                second.location,
                "one of #[complete] and #[fail]".into(),
            ))
        }
    }
}

/// The facts every quest has, written as an author would write them: `first` is its first stage,
/// and `finals` its final ones.
fn built_in_facts<'a>(
    arena: &'a Bump,
    location: TokenLocation,
    first: &'a str,
    finals: &[(&'a str, QuestOutcome)],
) -> [(&'static str, &'a ASTNode<'a>); 4] {
    let node = |kind| -> &'a ASTNode<'a> { arena.alloc(ASTNode::new(location, kind)) };
    let join = |op, lhs, rhs| node(NodeKind::BinaryExpr { op, lhs, rhs });
    let stage_is = |op, name| {
        join(
            op,
            node(NodeKind::Ident(QuestDecl::STAGE)),
            node(NodeKind::Ident(name)),
        )
    };
    let ended = |outcome| {
        finals
            .iter()
            .filter(|(_, o)| *o == outcome)
            .map(|(name, _)| stage_is(BinaryOp::Eq, *name))
            .reduce(|lhs, rhs| join(BinaryOp::LogOr, lhs, rhs))
            .unwrap_or_else(|| node(NodeKind::LitBool(false)))
    };
    let active = finals
        .iter()
        .fold(stage_is(BinaryOp::Ge, first), |lhs, (name, _)| {
            join(BinaryOp::LogAnd, lhs, stage_is(BinaryOp::Ne, *name))
        });
    [
        ("unstarted", stage_is(BinaryOp::Lt, first)),
        ("active", active),
        ("completed", ended(QuestOutcome::Completed)),
        ("failed", ended(QuestOutcome::Failed)),
    ]
}
