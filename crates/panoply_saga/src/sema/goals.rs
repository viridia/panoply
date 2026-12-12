//! Goal trees: a package's `goals` block, compiled to the [`GoalNodeDecl`]s its aspect declares,
//! each use of a `task` expanded in place ([behavior.md](../../../../docs/behavior.md), Format).

use std::any::TypeId;

use bevy::{
    platform::collections::HashMap,
    reflect::{
        PartialReflect, ReflectMut, TypeInfo, Typed,
        enums::{DynamicEnum, DynamicVariant, VariantInfo},
        list::DynamicList,
        structs::DynamicStruct,
        tuple::DynamicTuple,
    },
};
use smol_str::SmolStr;

use super::{
    aspect::field_type_info,
    build::ModuleExprs,
    decl::{Scope, ScopeType},
    expr::FunctionBody,
    resolve_types::resolve_types,
    types::ExprType,
};
use crate::{
    compiler::CompilationError,
    embed::goal_formula_result,
    host::{GOAL_NODE_FIELDS, HostState, Required},
    scripted::{GoalFormulaDecl, GoalNodeDecl, SourceLine},
    syntax::{
        ast::{ASTDecl, ASTGoalNode, ASTInteractionField, ASTNode, ASTTaskParam, NodeKind},
        location::TokenLocation,
        oper::UnaryOp,
    },
};

/// A task as its module declares it.
#[derive(Clone, Copy)]
pub(crate) struct TaskDecl<'a> {
    params: &'a [&'a ASTTaskParam<'a>],
    root: &'a ASTGoalNode<'a>,
}

/// The tasks `ast_decls` declare, by name. A name declared twice, or one a goal type has, is an
/// error.
pub(crate) fn collect_tasks<'a>(
    host: &HostState,
    ast_decls: &[&'a ASTNode<'a>],
) -> Result<HashMap<&'a str, TaskDecl<'a>>, CompilationError> {
    let mut tasks = HashMap::default();
    for ast_decl in ast_decls {
        let NodeKind::Decl(ASTDecl::Task { name, params, root }) = &ast_decl.kind else {
            continue;
        };
        if host.goal(name).is_some() || tasks.contains_key(name) {
            return Err(CompilationError::NameRedefinition(
                ast_decl.location,
                name.to_string(),
            ));
        }
        tasks.insert(*name, TaskDecl { params, root });
    }
    Ok(tasks)
}

/// A task's parameter bound to its argument, or to its default.
struct Binding<'a> {
    name: &'a str,
    value: &'a ASTNode<'a>,
    /// The frame the value is read in: its use's, or the package's for a default.
    frame: usize,
}

/// Where a node stands in its tree, which decides the node fields it may take.
#[derive(Clone, Copy)]
struct Place {
    root: bool,
    /// Its parent picks among its children by `weight`.
    weighed: bool,
}

/// Builds one package's trees.
pub(crate) struct GoalBuilder<'a, 'h> {
    host: &'h HostState,
    tasks: &'h HashMap<&'a str, TaskDecl<'a>>,
    path: &'h str,
    src: &'h str,
    /// The parameters bound by each task being expanded; frame 0, the package's, binds none.
    frames: Vec<Vec<Binding<'a>>>,
    /// The tasks being expanded, outermost first.
    expanding: Vec<&'a str>,
    /// Each formula to compile, a `when` or a goal's formula field: the index of the function
    /// reserved for it, its expression, and what it returns.
    pub(crate) formulas: Vec<(usize, &'a ASTNode<'a>, ExprType)>,
}

impl<'a, 'h> GoalBuilder<'a, 'h> {
    pub(crate) fn new(
        host: &'h HostState,
        tasks: &'h HashMap<&'a str, TaskDecl<'a>>,
        path: &'h str,
        src: &'h str,
    ) -> Self {
        Self {
            host,
            tasks,
            path,
            src,
            frames: vec![Vec::new()],
            expanding: Vec::new(),
            formulas: Vec::new(),
        }
    }

    /// The trees whose roots are `roots`, a `goals` block's.
    pub(crate) fn build(
        &mut self,
        roots: &'a [&'a ASTGoalNode<'a>],
        exprs: &mut ModuleExprs,
    ) -> Result<Vec<GoalNodeDecl>, CompilationError> {
        let place = Place {
            root: true,
            weighed: false,
        };
        roots
            .iter()
            .map(|root| self.node(root, 0, place, &[], exprs))
            .collect()
    }

    fn source(&self, location: TokenLocation) -> SourceLine {
        SourceLine::of(self.path, self.src, location.start())
    }

    /// The node `ast`, read in `frame`.
    fn node(
        &mut self,
        ast: &'a ASTGoalNode<'a>,
        frame: usize,
        place: Place,
        via: &[SourceLine],
        exprs: &mut ModuleExprs,
    ) -> Result<GoalNodeDecl, CompilationError> {
        let (node_fields, fields) = split_fields(ast.fields)?;
        let mut node = if let Some(&task) = self.tasks.get(ast.type_name) {
            self.expand(ast, task, &fields, frame, place, via, exprs)?
        } else if let Some(goal) = self.host.goal(ast.type_name) {
            let mut value = (goal.default)();
            let mut formulas = Vec::new();
            for field in &fields {
                let info = match goal.info {
                    TypeInfo::Struct(info) => info.field(field.name).and_then(|f| f.type_info()),
                    _ => None,
                };
                let Some(info) = info else {
                    return Err(CompilationError::UnknownField(
                        field.location,
                        ast.type_name.into(),
                        field.name.into(),
                    ));
                };
                if let Some(ret) = goal_formula_result(info.type_id()) {
                    let index = self.formula(field.value, frame, ret, exprs)?;
                    formulas.push((SmolStr::from(field.name), index));
                    continue;
                }
                let constant = self.constant(field.value, info, frame, field.name)?;
                let applied = match value.reflect_mut() {
                    ReflectMut::Struct(goal) => goal
                        .field_mut(field.name)
                        .is_some_and(|slot| slot.try_apply(constant.as_ref()).is_ok()),
                    _ => false,
                };
                if !applied {
                    return Err(not_a_constant(field.value, field.name, info));
                }
            }
            if let TypeInfo::Struct(info) = goal.info
                && let Some(missing) = info.iter().find(|field| {
                    field.has_attribute::<Required>()
                        && !fields.iter().any(|set| set.name == field.name())
                })
            {
                return Err(CompilationError::MissingArgument(
                    ast.location,
                    ast.type_name.into(),
                    missing.name().into(),
                ));
            }
            let child_place = Place {
                root: false,
                weighed: goal.weighs_children,
            };
            let children = ast
                .children
                .iter()
                .map(|child| self.node(child, frame, child_place, via, exprs))
                .collect::<Result<_, _>>()?;
            GoalNodeDecl {
                goal: goal.clone(),
                value,
                weight: None,
                timeout: None,
                cooldown: None,
                when: None,
                priority: None,
                lane: None,
                formulas,
                source: self.source(ast.location),
                via: via.to_vec(),
                children,
            }
        } else {
            return Err(CompilationError::UnknownGoal(
                ast.location,
                ast.type_name.into(),
            ));
        };
        self.node_fields(&mut node, &node_fields, frame, place, exprs)?;
        Ok(node)
    }

    /// A use of `task`: its root, its parameters bound to the use's arguments.
    #[expect(
        clippy::too_many_arguments,
        reason = "the state of one step of the walk"
    )]
    fn expand(
        &mut self,
        ast: &'a ASTGoalNode<'a>,
        task: TaskDecl<'a>,
        args: &[&'a ASTInteractionField<'a>],
        frame: usize,
        place: Place,
        via: &[SourceLine],
        exprs: &mut ModuleExprs,
    ) -> Result<GoalNodeDecl, CompilationError> {
        let name = ast.type_name;
        if self.expanding.contains(&name) {
            return Err(CompilationError::RecursiveTask(ast.location, name.into()));
        }
        if !ast.children.is_empty() {
            return Err(CompilationError::TaskWithChildren(
                ast.location,
                name.into(),
            ));
        }
        for arg in args {
            if !task.params.iter().any(|param| param.name == arg.name) {
                return Err(CompilationError::UnknownField(
                    arg.location,
                    name.into(),
                    arg.name.into(),
                ));
            }
        }
        let host_scope = Scope {
            parent: None,
            decls: &self.host.decls,
            scope_type: ScopeType::Host,
        };
        let mut bindings = Vec::with_capacity(task.params.len());
        for param in task.params {
            if bindings.iter().any(|b: &Binding| b.name == param.name) {
                return Err(CompilationError::NameRedefinition(
                    param.location,
                    param.name.to_string(),
                ));
            }
            let typ = resolve_types(&host_scope, param.typ)?;
            let Some(info) = field_type_info(&typ) else {
                return Err(CompilationError::Unsupported(
                    param.typ.location,
                    "parameters of this type",
                ));
            };
            let binding = match args.iter().find(|arg| arg.name == param.name) {
                Some(arg) => Binding {
                    name: param.name,
                    value: arg.value,
                    frame,
                },
                None => match param.default {
                    Some(default) => Binding {
                        name: param.name,
                        value: default,
                        frame: 0,
                    },
                    None => {
                        return Err(CompilationError::MissingArgument(
                            ast.location,
                            name.into(),
                            param.name.into(),
                        ));
                    }
                },
            };
            // Checked against its parameter's type here, so a wrong one is reported at its use.
            self.constant(binding.value, info, binding.frame, param.name)?;
            bindings.push(binding);
        }
        let mut via = via.to_vec();
        via.push(self.source(ast.location));
        self.frames.push(bindings);
        self.expanding.push(name);
        let root = self.node(task.root, self.frames.len() - 1, place, &via, exprs);
        self.expanding.pop();
        root
    }

    /// Reserves a function of the module for `value`, a formula read in `frame` and returning
    /// `ret`, whose body the builder fills.
    fn formula(
        &mut self,
        value: &'a ASTNode<'a>,
        frame: usize,
        ret: ExprType,
        exprs: &mut ModuleExprs,
    ) -> Result<GoalFormulaDecl, CompilationError> {
        if let Some(location) = self.mentions_param(value, frame) {
            // TODO(X190): pass a task's arguments to its formulas.
            return Err(CompilationError::Unsupported(
                location,
                "a task's parameters in a formula",
            ));
        }
        // Its parameter and return types are a formula's; the builder fills its body.
        let index = exprs.functions.len();
        exprs.functions.push(FunctionBody {
            body: None,
            params: Vec::new(),
            locals: Vec::new(),
            ret: ExprType::Void,
        });
        self.formulas.push((index, value, ret));
        let span = value.location;
        let source = self.src.get(span.start()..span.end()).unwrap_or_default();
        Ok(GoalFormulaDecl {
            index,
            source: source.into(),
        })
    }

    /// Sets the node fields of `fields` on `node`, which a task's root may already have.
    fn node_fields(
        &mut self,
        node: &mut GoalNodeDecl,
        fields: &[&'a ASTInteractionField<'a>],
        frame: usize,
        place: Place,
        exprs: &mut ModuleExprs,
    ) -> Result<(), CompilationError> {
        for field in fields {
            let redefined =
                || CompilationError::NameRedefinition(field.location, field.name.to_string());
            match field.name {
                "when" => {
                    if node.when.is_some() {
                        return Err(redefined());
                    }
                    node.when = Some(self.formula(field.value, frame, ExprType::Boolean, exprs)?);
                }
                "priority" | "lane" => {
                    if !place.root {
                        return Err(CompilationError::MisplacedNodeField(
                            field.location,
                            field.name.into(),
                            "on a tree's root",
                        ));
                    }
                    let (info, slot, lacks) = if field.name == "priority" {
                        let lacks = "priorities, which this host lacks";
                        (self.host.goal_priority, &mut node.priority, lacks)
                    } else {
                        (
                            self.host.goal_lane,
                            &mut node.lane,
                            "lanes, which this host lacks",
                        )
                    };
                    let Some(info) = info else {
                        return Err(CompilationError::Unsupported(field.location, lacks));
                    };
                    if slot.is_some() {
                        return Err(redefined());
                    }
                    *slot = Some(self.constant(field.value, info, frame, field.name)?);
                }
                name => {
                    let slot = match name {
                        // A root's weight counts in its voice lane's draw, checked as it is rooted.
                        "weight" if !place.weighed && !place.root => {
                            return Err(CompilationError::MisplacedNodeField(
                                field.location,
                                "weight".into(),
                                "by the child of a goal that picks by weight, or a tree's root",
                            ));
                        }
                        "weight" => &mut node.weight,
                        "timeout" => &mut node.timeout,
                        _ => &mut node.cooldown,
                    };
                    if slot.is_some() {
                        return Err(redefined());
                    }
                    let value = self.constant(field.value, f32::type_info(), frame, name)?;
                    *slot = value.try_downcast_ref::<f32>().copied();
                }
            }
        }
        Ok(())
    }

    /// The parameter bound in `frame` that `ast` names, if any, by where it names it.
    fn mentions_param(&self, ast: &ASTNode, frame: usize) -> Option<TokenLocation> {
        let bound = &self.frames[frame];
        if bound.is_empty() {
            return None;
        }
        let mut pending = vec![ast];
        while let Some(ast) = pending.pop() {
            match &ast.kind {
                NodeKind::Ident(name) if bound.iter().any(|b| b.name == *name) => {
                    return Some(ast.location);
                }
                NodeKind::Call(func, args) => {
                    pending.push(func);
                    pending.extend(args.iter());
                }
                NodeKind::ArrayLit(items) => pending.extend(items.iter()),
                NodeKind::FieldName(base, _) | NodeKind::FieldIndex(base, _) => pending.push(base),
                NodeKind::Index(base, index) => pending.extend([*base, *index]),
                NodeKind::Cast { arg, .. } | NodeKind::UnaryExpr { arg, .. } => pending.push(arg),
                NodeKind::BinaryExpr { lhs, rhs, .. } => pending.extend([*lhs, *rhs]),
                NodeKind::Block(stmts, result) => {
                    pending.extend(stmts.iter());
                    pending.extend(result.iter());
                }
                NodeKind::If {
                    condition,
                    then_block,
                    else_block,
                } => {
                    pending.extend([*condition, *then_block]);
                    pending.extend(else_block.iter());
                }
                _ => {}
            }
        }
        None
    }

    /// `ast`, read in `frame`, as a value of the type `info`, for the field `field`: a literal, a
    /// parameter, an enum variant by its name, with its values in parentheses, or a list, which
    /// is also how a struct's fields are written in order (`[x, y, z]` for a `Vec3`).
    fn constant(
        &self,
        ast: &'a ASTNode<'a>,
        info: &'static TypeInfo,
        frame: usize,
        field: &str,
    ) -> Result<Box<dyn PartialReflect>, CompilationError> {
        if let NodeKind::Ident(name) = ast.kind
            && let Some(binding) = self.frames[frame].iter().find(|b| b.name == name)
        {
            return self.constant(binding.value, info, binding.frame, field);
        }
        let fail = || not_a_constant(ast, field, info);
        if let Some(value) = primitive(ast, info.type_id()) {
            return Ok(value);
        }
        match info {
            TypeInfo::Enum(enum_info) if is_option(info) => {
                let some = enum_info.variant("Some").ok_or_else(fail)?;
                let VariantInfo::Tuple(some) = some else {
                    return Err(fail());
                };
                let inner = some
                    .field_at(0)
                    .and_then(|f| f.type_info())
                    .ok_or_else(fail)?;
                let mut tuple = DynamicTuple::default();
                tuple.insert_boxed(self.constant(ast, inner, frame, field)?);
                Ok(Box::new(DynamicEnum::new("Some", tuple)))
            }
            TypeInfo::Enum(enum_info) => {
                let (name, args): (&str, &[&ASTNode]) = match &ast.kind {
                    NodeKind::Ident(name) => (name, &[]),
                    NodeKind::Call(
                        ASTNode {
                            kind: NodeKind::Ident(name),
                            ..
                        },
                        args,
                    ) => (name, args),
                    _ => return Err(fail()),
                };
                let variant = match enum_info.variant(name).ok_or_else(fail)? {
                    VariantInfo::Unit(_) if args.is_empty() => DynamicVariant::Unit,
                    VariantInfo::Tuple(tuple) if tuple.field_len() == args.len() => {
                        let mut values = DynamicTuple::default();
                        for (index, arg) in args.iter().enumerate() {
                            let field_info = tuple
                                .field_at(index)
                                .and_then(|f| f.type_info())
                                .ok_or_else(fail)?;
                            values.insert_boxed(self.constant(arg, field_info, frame, field)?);
                        }
                        DynamicVariant::Tuple(values)
                    }
                    _ => return Err(fail()),
                };
                Ok(Box::new(DynamicEnum::new(name, variant)))
            }
            TypeInfo::Struct(struct_info) => {
                let NodeKind::ArrayLit(items) = ast.kind else {
                    return Err(fail());
                };
                if items.len() != struct_info.field_len() {
                    return Err(fail());
                }
                let mut value = DynamicStruct::default();
                for (item, field_info) in items.iter().zip(struct_info.iter()) {
                    let item_info = field_info.type_info().ok_or_else(fail)?;
                    value.insert_boxed(
                        field_info.name(),
                        self.constant(item, item_info, frame, field)?,
                    );
                }
                Ok(Box::new(value))
            }
            TypeInfo::List(list_info) => {
                let NodeKind::ArrayLit(items) = ast.kind else {
                    return Err(fail());
                };
                let item_info = list_info.item_info().ok_or_else(fail)?;
                let mut list = DynamicList::default();
                for item in items.iter() {
                    list.push_box(self.constant(item, item_info, frame, field)?);
                }
                Ok(Box::new(list))
            }
            _ => Err(fail()),
        }
    }
}

/// `fields` split into the node fields any node takes, and the rest. A field written twice is an
/// error.
fn split_fields<'a>(
    fields: &[&'a ASTInteractionField<'a>],
) -> Result<
    (
        Vec<&'a ASTInteractionField<'a>>,
        Vec<&'a ASTInteractionField<'a>>,
    ),
    CompilationError,
> {
    for (index, field) in fields.iter().enumerate() {
        if fields[..index].iter().any(|f| f.name == field.name) {
            return Err(CompilationError::NameRedefinition(
                field.location,
                field.name.to_string(),
            ));
        }
    }
    Ok(fields
        .iter()
        .partition(|field| GOAL_NODE_FIELDS.contains(&field.name)))
}

fn not_a_constant(ast: &ASTNode, field: &str, info: &TypeInfo) -> CompilationError {
    CompilationError::NotAConstant(
        ast.location,
        field.into(),
        SmolStr::from(info.type_path_table().short_path()),
    )
}

fn is_option(info: &TypeInfo) -> bool {
    info.type_path_table().module_path() == Some("core::option")
        && info.type_path_table().ident() == Some("Option")
}

/// `ast` as a value of the primitive type `type_id`: a boolean, a string or a number, an integer
/// where a float is wanted, and a number negated.
fn primitive(ast: &ASTNode, type_id: TypeId) -> Option<Box<dyn PartialReflect>> {
    let (kind, negated) = match &ast.kind {
        NodeKind::UnaryExpr {
            op: UnaryOp::Neg,
            arg,
        } => (&arg.kind, true),
        kind => (kind, false),
    };
    let sign = if negated { -1.0 } else { 1.0 };
    let float = match kind {
        NodeKind::LitFloat(n, _) => Some(n * sign),
        NodeKind::LitInt(n, _) => Some(*n as f64 * sign),
        _ => None,
    };
    let int = match kind {
        NodeKind::LitInt(n, _) => Some(if negated { -n } else { *n }),
        _ => None,
    };
    Some(match kind {
        NodeKind::LitBool(b) if !negated && type_id == TypeId::of::<bool>() => Box::new(*b),
        NodeKind::LitString(s) if !negated && type_id == TypeId::of::<String>() => {
            Box::new(s.to_string())
        }
        _ if type_id == TypeId::of::<f32>() => Box::new(float? as f32),
        _ if type_id == TypeId::of::<f64>() => Box::new(float?),
        _ if type_id == TypeId::of::<i32>() => Box::new(i32::try_from(int?).ok()?),
        _ if type_id == TypeId::of::<i64>() => Box::new(int?),
        _ if type_id == TypeId::of::<u32>() => Box::new(u32::try_from(int?).ok()?),
        _ if type_id == TypeId::of::<usize>() => Box::new(usize::try_from(int?).ok()?),
        _ => return None,
    })
}
