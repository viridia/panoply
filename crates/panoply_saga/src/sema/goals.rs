//! Goal trees: a package's `goals` block, compiled to the [`GoalNodeDecl`]s its aspect declares,
//! each use of a `task` expanded in place ([behavior.md](../../../../docs/behavior.md), Format).

use core::ops::ControlFlow;
use std::{any::TypeId, sync::Arc};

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
use bumpalo::Bump;
use smol_str::SmolStr;

use super::{
    aspect::field_type_info,
    build::ModuleExprs,
    decl::{DeclKind, DeclVisibility, Scope, ScopeType},
    expr::FunctionBody,
    resolve_types::resolve_types,
    types::ExprType,
};
use crate::{
    ScriptModule,
    compiler::{CompilationError, format_error},
    embed::goal_formula_result,
    host::{GOAL_NODE_FIELDS, HostState, Required},
    scripted::{GoalFormulaDecl, GoalNodeDecl, SourceLine},
    syntax::{
        ast::{ASTDecl, ASTGoalNode, ASTInteractionField, ASTNode, ASTTaskParam, NodeKind},
        location::TokenLocation,
        oper::UnaryOp,
        parser::formula_parser,
        visit::{Visit, walk},
    },
};

/// A task as its module declares it.
#[derive(Clone, Copy)]
pub(crate) struct TaskDecl<'a> {
    params: &'a [&'a ASTTaskParam<'a>],
    root: &'a ASTGoalNode<'a>,
    /// The module that declares it, by its index in [`TaskScopes::homes`].
    home: usize,
    public: bool,
}

/// One module's tasks, as names in its goal trees and tasks find them.
struct TaskHome<'a> {
    /// Its path and source, which locate the source lines of the nodes its tasks expand to.
    path: &'a str,
    src: &'a str,
    /// The tasks it names bare: those it declares, and those it imports by name.
    tasks: HashMap<&'a str, TaskDecl<'a>>,
    /// The modules it imports as namespaces that declare tasks, by name, as indices of homes.
    namespaces: HashMap<&'a str, usize>,
}

/// The tasks a module's goal trees can use, and those its imported tasks can use in turn.
///
/// # Why a scope per module
///
/// A task's use is expanded in place, from the task's AST (D131). A task the module declares has
/// its AST in this compilation's arena. An imported task's AST is gone: it lived in the arena of
/// its own module's compilation. So its module's source, which the compiled module keeps, is parsed
/// again into this compilation's arena.
///
/// Names inside a task mean what they mean in the module declaring it, not in the module using
/// it: `Chop`'s body may use a task `work.saga` imports, which the user's module may never have
/// heard of. So each module whose tasks may be expanded gets a home: its own tasks, and the names
/// and namespaces it imports. Expanding a task switches to its home (each frame of the
/// [`GoalBuilder`] records one), and its nodes' source lines name its module.
///
/// Home 0 is the module compiling. The rest are the modules [`modules_with_tasks`] lists, each
/// once, however many modules on the way import it.
///
/// [`modules_with_tasks`]: super::imports::modules_with_tasks
// TODO(PAN210): tasks compiled once, as templates, rather than parsed again by every user.
pub(crate) struct TaskScopes<'a> {
    homes: Vec<TaskHome<'a>>,
}

impl<'a> TaskScopes<'a> {
    /// The scopes of `module`, whose AST is `ast` and source `src`, and of the modules
    /// `task_modules` holds, whose sources are parsed into `arena`.
    pub(crate) fn new(
        host: &HostState,
        module: &ScriptModule,
        ast: &'a ASTNode<'a>,
        src: &'a str,
        task_modules: &'a [Arc<ScriptModule>],
        arena: &'a Bump,
    ) -> Result<Self, CompilationError> {
        let NodeKind::Module(ast_decls) = &ast.kind else {
            return Err(CompilationError::Internal(ast.location, "module root"));
        };
        let mut homes = vec![TaskHome::new(arena.alloc_str(&module.path), src)];
        homes[0].declare(host, ast_decls, 0)?;
        // Each imported module's own tasks first, so that linking, below, finds every home's.
        for (index, imported) in task_modules.iter().enumerate() {
            let home = index + 1;
            let src: &'a str = &imported.source;
            let parsed = formula_parser::module(src, arena).map_err(|_| {
                CompilationError::Internal(ast.location, "an imported module's source")
            })?;
            let NodeKind::Module(decls) = &parsed.kind else {
                return Err(CompilationError::Internal(ast.location, "module root"));
            };
            homes.push(TaskHome::new(&imported.path, src));
            homes[home].declare(host, decls, home)?;
        }
        let mut scopes = Self { homes };
        let home_of = |m: &Arc<ScriptModule>| {
            task_modules
                .iter()
                .position(|held| Arc::ptr_eq(held, m))
                .map(|index| index + 1)
        };
        scopes.link(0, module, arena, &home_of);
        for (index, imported) in task_modules.iter().enumerate() {
            scopes.link(index + 1, imported, arena, &home_of);
        }
        Ok(scopes)
    }

    /// Adds to home `home` the tasks `module`, its module, imports by name, and its namespaces
    /// that declare tasks. `home_of` finds the home of an imported module.
    fn link(
        &mut self,
        home: usize,
        module: &ScriptModule,
        arena: &'a Bump,
        home_of: &impl Fn(&Arc<ScriptModule>) -> Option<usize>,
    ) {
        for (name, decl) in module.module_decls.iter() {
            let DeclKind::ImportedTask { import } = decl.kind else {
                continue;
            };
            let Some(from) = home_of(&module.imports[import]) else {
                continue;
            };
            // Only what that module declares itself: imports are not re-exported. `bind` saw
            // to it that the task is `pub`.
            let task = self.homes[from]
                .tasks
                .get(name.as_str())
                .copied()
                .filter(|task| task.home == from);
            if let Some(task) = task {
                self.homes[home].tasks.insert(arena.alloc_str(name), task);
            }
        }
        for (name, import) in module.namespaces.iter() {
            if let Some(from) = home_of(&module.imports[*import]) {
                self.homes[home]
                    .namespaces
                    .insert(arena.alloc_str(name), from);
            }
        }
    }

    /// The task a goal node in home `home` names as `namespace::name`, or bare. One named through
    /// a namespace may be private, which the caller reports.
    fn find(&self, home: usize, namespace: Option<&str>, name: &str) -> Option<TaskDecl<'a>> {
        let Some(namespace) = namespace else {
            return self.homes[home].tasks.get(name).copied();
        };
        let from = *self.homes[home].namespaces.get(namespace)?;
        self.homes[from]
            .tasks
            .get(name)
            .copied()
            .filter(|task| task.home == from)
    }
}

impl<'a> TaskHome<'a> {
    fn new(path: &'a str, src: &'a str) -> Self {
        Self {
            path,
            src,
            tasks: HashMap::default(),
            namespaces: HashMap::default(),
        }
    }

    /// Adds the tasks `ast_decls` declare, as home `home`'s. A name declared twice, or one a
    /// goal type has, is an error.
    fn declare(
        &mut self,
        host: &HostState,
        ast_decls: &'a [&'a ASTNode<'a>],
        home: usize,
    ) -> Result<(), CompilationError> {
        for ast_decl in ast_decls {
            let NodeKind::Decl(ASTDecl::Task {
                name,
                visibility,
                params,
                root,
            }) = &ast_decl.kind
            else {
                continue;
            };
            if host.goal(name).is_some() || self.tasks.contains_key(name) {
                return Err(CompilationError::NameRedefinition(
                    ast_decl.location,
                    name.to_string(),
                ));
            }
            self.tasks.insert(
                *name,
                TaskDecl {
                    params,
                    root,
                    home,
                    public: *visibility == DeclVisibility::Public,
                },
            );
        }
        Ok(())
    }
}

/// A task's parameter bound to its argument, or to its default.
struct Binding<'a> {
    name: &'a str,
    value: &'a ASTNode<'a>,
    /// The frame the value is read in: its use's, or for a default, a frame of the task's own
    /// module that binds nothing.
    frame: usize,
}

/// What a task's expansion reads names in: the parameters it binds, and the module whose names
/// its nodes use, its home in [`TaskScopes`].
struct Frame<'a> {
    home: usize,
    bindings: Vec<Binding<'a>>,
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
    tasks: &'h TaskScopes<'a>,
    /// A frame for each use of a task expanded so far, and for each module whose task defaults
    /// were read; frame 0 is the package's, in home 0, binding nothing. Frames are never removed,
    /// so a binding's frame index stays valid.
    frames: Vec<Frame<'a>>,
    /// The tasks being expanded, outermost first, by home and name.
    expanding: Vec<(usize, &'a str)>,
    /// Each formula to compile, a `when` or a goal's formula field: the index of the function
    /// reserved for it, its expression, and what it returns.
    pub(crate) formulas: Vec<(usize, &'a ASTNode<'a>, ExprType)>,
}

impl<'a, 'h> GoalBuilder<'a, 'h> {
    pub(crate) fn new(host: &'h HostState, tasks: &'h TaskScopes<'a>) -> Self {
        Self {
            host,
            tasks,
            frames: vec![Frame {
                home: 0,
                bindings: Vec::new(),
            }],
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

    /// The source line of `location`, in the module of frame `frame`.
    fn source(&self, location: TokenLocation, frame: usize) -> SourceLine {
        let home = &self.tasks.homes[self.frames[frame].home];
        SourceLine::of(home.path, home.src, location.start())
    }

    /// A frame of home `home` that binds nothing, which a task's defaults are read in.
    fn home_frame(&mut self, home: usize) -> usize {
        if let Some(frame) = self
            .frames
            .iter()
            .position(|f| f.home == home && f.bindings.is_empty())
        {
            return frame;
        }
        self.frames.push(Frame {
            home,
            bindings: Vec::new(),
        });
        self.frames.len() - 1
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
        let home = self.frames[frame].home;
        let task = self.tasks.find(home, ast.namespace, ast.type_name);
        let mut node = if let Some(task) = task {
            if ast.namespace.is_some() && !task.public {
                return Err(CompilationError::PrivateImport(
                    ast.location,
                    ast.type_name.into(),
                ));
            }
            self.expand(ast, task, &fields, frame, place, via, exprs)?
        } else if let Some(goal) = self
            .host
            .goal(ast.type_name)
            .filter(|_| ast.namespace.is_none())
        {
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
                source: self.source(ast.location, frame),
                via: via.to_vec(),
                children,
            }
        } else {
            let name = match ast.namespace {
                Some(namespace) => format!("{namespace}::{}", ast.type_name).into(),
                None => ast.type_name.into(),
            };
            return Err(CompilationError::UnknownGoal(ast.location, name));
        };
        self.node_fields(&mut node, &node_fields, frame, place, exprs)?;
        Ok(node)
    }

    /// A use of `task`: its root, its parameters bound to the use's arguments.
    ///
    /// Errors in the use itself, an unknown or missing argument or one of the wrong type, are
    /// located at the use, in the module compiling. Errors in the task, in its parameters or its
    /// tree, are located in the task's own module. When that is another module, an error there
    /// would be shown against the wrong source, so it is wrapped in [`CompilationError::InTask`]:
    /// located at the use, carrying the error formatted against the task's module. An imported
    /// task compiled with its module, so this is only ever an error that use exposes, as a
    /// formula in an imported task, or a task its module declares but never uses.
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
        if self.expanding.contains(&(task.home, name)) {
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
        let use_home = self.frames[frame].home;
        let in_task = |tasks: &TaskScopes, err: CompilationError| {
            if task.home == use_home {
                return err;
            }
            let home = &tasks.homes[task.home];
            CompilationError::InTask(
                ast.location,
                name.into(),
                format_error(home.path, home.src, &err),
            )
        };
        let host_scope = Scope {
            parent: None,
            decls: &self.host.decls,
            scope_type: ScopeType::Host,
        };
        let mut bindings = Vec::with_capacity(task.params.len());
        for param in task.params {
            if bindings.iter().any(|b: &Binding| b.name == param.name) {
                return Err(in_task(
                    self.tasks,
                    CompilationError::NameRedefinition(param.location, param.name.to_string()),
                ));
            }
            let typ =
                resolve_types(&host_scope, param.typ).map_err(|err| in_task(self.tasks, err))?;
            let Some(info) = field_type_info(&typ) else {
                return Err(in_task(
                    self.tasks,
                    CompilationError::Unsupported(param.typ.location, "parameters of this type"),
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
                        frame: self.home_frame(task.home),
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
            // A default is the task's own, so its error is the task's.
            let checked = self.constant(binding.value, info, binding.frame, param.name);
            match checked {
                Err(err) if binding.frame != frame => return Err(in_task(self.tasks, err)),
                checked => checked?,
            };
            bindings.push(binding);
        }
        let mut via = via.to_vec();
        via.push(self.source(ast.location, frame));
        self.frames.push(Frame {
            home: task.home,
            bindings,
        });
        self.expanding.push((task.home, name));
        let root = self.node(task.root, self.frames.len() - 1, place, &via, exprs);
        self.expanding.pop();
        root.map_err(|err| in_task(self.tasks, err))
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
        if self.frames[frame].home != 0 {
            // A formula compiles into the module compiling, whose names are not the task's
            // module's, so a formula written in an imported task cannot compile here.
            return Err(CompilationError::Unsupported(
                value.location,
                "a formula in an imported task",
            ));
        }
        if let Some(location) = self.mentions_param(value, frame) {
            // TODO(PAN210): pass a task's arguments to its formulas.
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
        let source = self.tasks.homes[0]
            .src
            .get(span.start()..span.end())
            .unwrap_or_default();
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
    fn mentions_param(&self, ast: &'a ASTNode<'a>, frame: usize) -> Option<TokenLocation> {
        let bound = &self.frames[frame].bindings;
        if bound.is_empty() {
            return None;
        }
        walk(ast, |visit| match visit {
            Visit::Node(ASTNode {
                kind: NodeKind::Ident(name),
                location,
            }) if bound.iter().any(|b| b.name == *name) => ControlFlow::Break(*location),
            _ => ControlFlow::Continue(()),
        })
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
            && let Some(binding) = self.frames[frame].bindings.iter().find(|b| b.name == name)
        {
            let value = self.constant(binding.value, info, binding.frame, field);
            // The argument is in another module than this mention of its parameter, so an error
            // in it is located here, where the parameter's use and its type disagree, which
            // `expand` then reports against this module's source.
            if self.frames[binding.frame].home != self.frames[frame].home {
                return value.map_err(|_| not_a_constant(ast, field, info));
            }
            return value;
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
