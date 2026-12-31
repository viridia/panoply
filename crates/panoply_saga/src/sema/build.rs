//! AST to typed tree: name resolution and type constraints.

use std::{any::TypeId, sync::Arc};

use bevy::{ecs::entity::Entity, reflect::TypeInfo};
use bumpalo::Bump;
use smol_str::SmolStr;

use super::{
    aspect::{MemberFn, build_aspects},
    check::check_types,
    decl::{Decl, DeclKind, DeclTable, DeclVisibility, FunctionParam, Scope, ScopeType},
    expr::{Expr, ExprKind, FunctionBody},
    goals::TaskScopes,
    imports::ImportedModules,
    infer::TypeInference,
    quest::build_quests,
    resolve_types::resolve_types,
    types::{ExprType, FunctionType, TypeTable},
};
use crate::{
    ScriptModule,
    compiler::{CompilationError, QUESTS_ELSEWHERE},
    host::{HostState, HostType},
    quest::{NAMESPACE, QuestCall, QuestDecl},
    scripted::{AspectDecl, MemberKind},
    syntax::{
        ast::{ASTDecl, ASTNode, FloatSuffix, IntegerSuffix, NodeKind},
        location::TokenLocation,
        oper::{BinaryOp, UnaryOp},
    },
};

/// The typed trees of a module's functions, and the types they refer to.
#[derive(Default)]
pub(crate) struct ModuleExprs<'e> {
    pub(crate) functions: Vec<FunctionBody<'e>>,
    pub(crate) types: TypeTable,
}

impl ModuleExprs<'_> {
    /// Reserves a function, to be filled in once every declaration exists, and returns its index.
    pub(crate) fn reserve(&mut self) -> usize {
        self.functions.push(FunctionBody {
            body: None,
            params: Vec::new(),
            locals: Vec::new(),
            ret: ExprType::Void,
        });
        self.functions.len() - 1
    }
}

/// What a module can name besides its own declarations, its imports' and the host's.
#[derive(Clone, Copy)]
pub(crate) struct ModuleNames<'n, 'a> {
    /// The tasks its goal trees use.
    pub(crate) tasks: &'n TaskScopes<'a>,
    /// The quests its functions and aspects name. Its own quests may name none.
    pub(crate) quests: &'n [Arc<QuestDecl>],
}

pub(crate) fn build_module_exprs<'a, 'e>(
    host: &HostState,
    module: &mut ScriptModule,
    ast: &'a ASTNode<'a>,
    ast_arena: &'a Bump,
    names: ModuleNames<'_, 'a>,
    arena: &'e Bump,
) -> Result<ModuleExprs<'e>, CompilationError> {
    let NodeKind::Module(ast_decls) = &ast.kind else {
        return Err(CompilationError::Internal(ast.location, "module root"));
    };
    let mut exprs = ModuleExprs::default();
    create_decls(module, &mut exprs, ast_decls)?;
    let mut members = build_aspects(host, module, &mut exprs, ast_decls, names.tasks)?;
    members.extend(build_quests(module, &mut exprs, ast_decls, ast_arena)?);
    resolve_decl_types(host, module, ast_decls)?;
    build_function_bodies(host, module, ast_decls, names.quests, &mut exprs, arena)?;
    build_member_bodies(host, module, &members, names.quests, &mut exprs, arena)?;
    Ok(exprs)
}

/// Builds the functions that belong to the module's aspects and quests. Each names its owner's
/// fields bare, and reads the module's aspects through their accessors. A goal's that fails
/// disables its aspect, leaving its function empty.
fn build_member_bodies<'e>(
    host: &HostState,
    module: &mut ScriptModule,
    members: &[MemberFn<'_>],
    quests: &[Arc<QuestDecl>],
    exprs: &mut ModuleExprs<'e>,
    arena: &'e Bump,
) -> Result<(), CompilationError> {
    let aspects = in_scope(module);
    let imports = ImportedModules::of(module);
    let names = MemberNames {
        aspects: &aspects,
        imports: &imports,
        quests,
    };
    for member in members {
        let disabled = !member.quest
            && !module
                .aspects
                .iter()
                .any(|aspect| Arc::ptr_eq(aspect, &member.aspect));
        if disabled {
            continue;
        }
        match build_member_body(host, module, names, member, exprs, arena) {
            Ok(function) => exprs.functions[member.index] = function,
            Err(err) if member.goal => {
                module
                    .aspects
                    .retain(|aspect| !Arc::ptr_eq(aspect, &member.aspect));
                module.disabled.push((member.aspect.name.clone(), err));
            }
            Err(err) => return Err(err),
        }
    }
    Ok(())
}

/// What the members of a module's aspects and quests can name, besides what is in their scopes.
#[derive(Clone, Copy)]
struct MemberNames<'n> {
    aspects: &'n [Arc<AspectDecl>],
    imports: &'n ImportedModules,
    /// The quests an aspect's members can name.
    quests: &'n [Arc<QuestDecl>],
}

/// One function [`build_member_bodies`] builds.
fn build_member_body<'e>(
    host: &HostState,
    module: &mut ScriptModule,
    names: MemberNames,
    member: &MemberFn<'_>,
    exprs: &mut ModuleExprs<'e>,
    arena: &'e Bump,
) -> Result<FunctionBody<'e>, CompilationError> {
    let host_scope = Scope {
        parent: None,
        decls: &host.decls,
        scope_type: ScopeType::Host,
    };
    let module_scope = Scope {
        parent: Some(&host_scope),
        decls: &module.module_decls,
        scope_type: ScopeType::Module,
    };
    let aspect_scope = Scope {
        parent: Some(&module_scope),
        decls: &member.scope,
        scope_type: ScopeType::Aspect,
    };
    let mut builder = FunctionBuilder::new(host, names.aspects, arena, &mut exprs.types);
    builder.own_aspect = Some(member.aspect.clone());
    builder.own_index = Some(member.index);
    builder.quest = member.quest;
    builder.effect = member.effect;
    builder.imports = Some(names.imports);
    builder.quests = (!member.quest).then_some(names.quests);
    // One list of reads, and one of quest calls, for the module, which every function's indices
    // name.
    builder.scripted_reads = core::mem::take(&mut module.scripted_reads);
    builder.quest_calls = core::mem::take(&mut module.quest_calls);
    let body = builder.build_expr(member.value, &aspect_scope);
    module.scripted_reads = core::mem::take(&mut builder.scripted_reads);
    module.quest_calls = core::mem::take(&mut builder.quest_calls);
    let body = body?;
    // A quest's functions run only on its own entity, which has all they read.
    if !member.quest {
        builder.take_self_components(module);
    }
    builder.finish(body, member.ret.clone(), Vec::new())
}

/// What a formula embedded in an asset can name besides the host's names and those of modules.
pub(crate) struct FormulaNames<'n> {
    /// The scripted aspects it reads through their accessors.
    pub(crate) scripted: &'n [Arc<AspectDecl>],
    /// The quests it names.
    pub(crate) quests: &'n [Arc<QuestDecl>],
}

/// The typed tree of a formula. An `effect` may also call host commands and quests' actions, and
/// write the components the host lets scripts write; having no aspect of its own, it has no state
/// to write bare.
pub(crate) fn build_formula_exprs<'e>(
    host: &HostState,
    module: &mut ScriptModule,
    ast: &ASTNode,
    ret_type: ExprType,
    effect: bool,
    names: FormulaNames,
    arena: &'e Bump,
) -> Result<ModuleExprs<'e>, CompilationError> {
    // The `formula` rule produces a block.
    let NodeKind::Block(stmts, result) = &ast.kind else {
        return Err(CompilationError::Internal(ast.location, "formula root"));
    };
    let mut exprs = ModuleExprs::default();

    let host_scope = Scope {
        parent: None,
        decls: &host.decls,
        scope_type: ScopeType::Host,
    };
    let module_scope = Scope {
        parent: Some(&host_scope),
        decls: &module.module_decls,
        scope_type: ScopeType::Module,
    };

    let imports = ImportedModules::of(module);
    let mut builder = FunctionBuilder::new(host, names.scripted, arena, &mut exprs.types);
    builder.effect = effect;
    builder.imports = Some(&imports);
    builder.quests = Some(names.quests);
    let body = builder.build_block(ast, &module_scope, stmts, result)?;
    builder.take_self_components(module);
    module.scripted_reads = core::mem::take(&mut builder.scripted_reads);
    module.quest_calls = core::mem::take(&mut builder.quest_calls);
    let function = builder.finish(body, ret_type.clone(), Vec::new())?;
    exprs.functions.push(function);

    module.module_decls.insert(
        ScriptModule::DEFAULT.into(),
        Decl {
            location: ast.location,
            visibility: DeclVisibility::Private,
            typ: ExprType::Function(Arc::new(FunctionType {
                params: Vec::new(),
                ret: ret_type,
            })),
            kind: DeclKind::Function {
                index: 0,
                effect_only: effect,
            },
        },
    );
    Ok(exprs)
}

/// Populate the module scope with all of the declarations.
fn create_decls(
    module: &mut ScriptModule,
    exprs: &mut ModuleExprs,
    ast_decls: &[&ASTNode],
) -> Result<(), CompilationError> {
    for ast_decl in ast_decls {
        match &ast_decl.kind {
            // Bound already, by `resolve_imports`.
            NodeKind::Import(..) => {}
            NodeKind::Decl(ASTDecl::Function {
                name,
                visibility,
                is_action,
                ..
            }) => {
                if module.module_decls.contains_key(*name) {
                    return Err(CompilationError::FunctionRedefinition(
                        ast_decl.location,
                        name.to_string(),
                    ));
                }
                // The parameter and return types are filled in once every declaration exists.
                let index = exprs.reserve();
                module.module_decls.insert(
                    (*name).into(),
                    Decl {
                        location: ast_decl.location,
                        visibility: *visibility,
                        typ: ExprType::None,
                        kind: DeclKind::Function {
                            index,
                            effect_only: *is_action,
                        },
                    },
                );
            }
            // TODO(X91): module-level constants.
            NodeKind::Decl(ASTDecl::Let { .. }) => {
                return Err(CompilationError::Unsupported(
                    ast_decl.location,
                    "module-level variables",
                ));
            }
            // TODO(X87): script-declared structs.
            NodeKind::Decl(ASTDecl::Struct) => {
                return Err(CompilationError::Unsupported(
                    ast_decl.location,
                    "struct declarations",
                ));
            }
            // Declared by `build_aspects` and `build_quests`.
            NodeKind::Decl(ASTDecl::Aspect { .. } | ASTDecl::Quest { .. }) => {}
            // Expanded where goal trees use them; listed for the modules importing them.
            NodeKind::Decl(ASTDecl::Task {
                name, visibility, ..
            }) => {
                if module.module_decls.contains_key(*name) {
                    return Err(CompilationError::NameRedefinition(
                        ast_decl.location,
                        name.to_string(),
                    ));
                }
                module.tasks.push(((*name).into(), *visibility));
            }
            _ => return Err(CompilationError::ExpectDeclaration(ast_decl.location)),
        }
    }
    Ok(())
}

/// Assign the parameter and return types of each function.
fn resolve_decl_types(
    host: &HostState,
    module: &mut ScriptModule,
    ast_decls: &[&ASTNode],
) -> Result<(), CompilationError> {
    let host_scope = Scope {
        parent: None,
        decls: &host.decls,
        scope_type: ScopeType::Host,
    };

    for ast_decl in ast_decls {
        let NodeKind::Decl(ASTDecl::Function {
            name, params, ret, ..
        }) = &ast_decl.kind
        else {
            continue;
        };
        let module_scope = Scope {
            parent: Some(&host_scope),
            decls: &module.module_decls,
            scope_type: ScopeType::Module,
        };
        let ret = match ret {
            None => ExprType::Void,
            Some(ret) => resolve_types(&module_scope, ret)?,
        };
        let mut mapped = Vec::with_capacity(params.len());
        for (index, p) in params.iter().enumerate() {
            if mapped.iter().any(|m: &FunctionParam| m.name == p.name) {
                return Err(CompilationError::NameRedefinition(
                    p.location,
                    p.name.to_string(),
                ));
            }
            mapped.push(FunctionParam {
                location: p.location,
                name: p.name.into(),
                typ: resolve_types(&module_scope, p.typ)?,
                index,
            });
        }
        let Some(decl) = module.module_decls.get_mut(*name) else {
            return Err(CompilationError::Internal(
                ast_decl.location,
                "function decl",
            ));
        };
        decl.typ = ExprType::Function(Arc::new(FunctionType {
            params: mapped,
            ret,
        }));
    }
    Ok(())
}

fn build_function_bodies<'e>(
    host: &HostState,
    module: &mut ScriptModule,
    ast_decls: &[&ASTNode],
    quests: &[Arc<QuestDecl>],
    exprs: &mut ModuleExprs<'e>,
    arena: &'e Bump,
) -> Result<(), CompilationError> {
    let host_scope = Scope {
        parent: None,
        decls: &host.decls,
        scope_type: ScopeType::Host,
    };
    let aspects = in_scope(module);
    let imports = ImportedModules::of(module);

    for ast_decl in ast_decls {
        let NodeKind::Decl(ASTDecl::Function { name, body, .. }) = &ast_decl.kind else {
            continue;
        };
        let Some(Decl {
            kind: DeclKind::Function { index, effect_only },
            typ: ExprType::Function(ftype),
            ..
        }) = module.module_decls.get(*name)
        else {
            return Err(CompilationError::Internal(
                ast_decl.location,
                "function decl",
            ));
        };
        let (index, effect_only) = (*index, *effect_only);
        let ftype = ftype.clone();

        let mut param_decls = DeclTable::default();
        for param in ftype.params.iter() {
            param_decls.insert(
                param.name.clone(),
                Decl {
                    location: param.location,
                    visibility: DeclVisibility::Public,
                    typ: param.typ.clone(),
                    kind: DeclKind::Param { index: param.index },
                },
            );
        }
        let module_scope = Scope {
            parent: Some(&host_scope),
            decls: &module.module_decls,
            scope_type: ScopeType::Module,
        };
        let param_scope = Scope {
            parent: Some(&module_scope),
            decls: &param_decls,
            scope_type: ScopeType::Param,
        };

        let mut builder = FunctionBuilder::new(host, &aspects, arena, &mut exprs.types);
        builder.imports = Some(&imports);
        builder.effect = effect_only;
        builder.pure_fn = (!effect_only).then_some(*name);
        builder.quests = Some(quests);
        // One list of each for the module, as `build_member_body` has them.
        builder.scripted_reads = core::mem::take(&mut module.scripted_reads);
        builder.quest_calls = core::mem::take(&mut module.quest_calls);
        let body_expr = builder.build_expr(body, &param_scope)?;
        module.scripted_reads = core::mem::take(&mut builder.scripted_reads);
        module.quest_calls = core::mem::take(&mut builder.quest_calls);
        builder.take_self_components(module);
        let params = ftype.params.iter().map(|p| p.typ.clone()).collect();
        exprs.functions[index] = builder.finish(body_expr, ftype.ret.clone(), params)?;
    }
    Ok(())
}

/// Builds one function's typed tree.
struct FunctionBuilder<'h, 'e, 't> {
    host: &'h HostState,
    arena: &'e Bump,
    types: &'t mut TypeTable,
    /// Where this function's types start in the table: its inference variables are its own.
    first_type: usize,
    inference: TypeInference,
    locals: Vec<ExprType>,
    /// How deeply `build_expr` has recursed: the tree's depth, which the passes after it recurse
    /// to as well.
    depth: usize,
    /// The components the function reads from `self`, for its module's
    /// [`ScriptModule::self_components`].
    self_components: Vec<TypeId>,
    /// The scripted aspects the function can read, by their accessors.
    scripted: &'h [Arc<AspectDecl>],
    /// The scripted aspects it reads, which `ExprKind::ScriptedField` names by index.
    scripted_reads: Vec<Arc<AspectDecl>>,
    /// The scripted aspects it reads from `self`.
    self_aspects: Vec<Arc<AspectDecl>>,
    /// The aspect, or the quest's state, this function belongs to, whose fields it names bare.
    own_aspect: Option<Arc<AspectDecl>>,
    /// Its index in the module, if it belongs to one.
    own_index: Option<usize>,
    /// Whether it belongs to a quest, which has no `self`.
    quest: bool,
    /// Whether it is an effect, which may write its aspect's state, and call host commands and
    /// actions.
    effect: bool,
    /// Its name, if it is a `fn`, which is pure: for errors.
    pure_fn: Option<&'h str>,
    /// The modules its module imports as namespaces, for names qualified through one.
    imports: Option<&'h ImportedModules>,
    /// The quests its module or formula names, unless it is a quest's own; only with them is
    /// `quests` a namespace.
    quests: Option<&'h [Arc<QuestDecl>]>,
    /// The members of them it names, which `ExprKind::QuestMemberRef` names by index.
    quest_calls: Vec<QuestCall>,
}

/// How deep a typed tree may be. A long chain of binary operators is as deep as it is long.
const MAX_DEPTH: usize = 256;

impl<'h, 'e, 't> FunctionBuilder<'h, 'e, 't> {
    fn new(
        host: &'h HostState,
        scripted: &'h [Arc<AspectDecl>],
        arena: &'e Bump,
        types: &'t mut TypeTable,
    ) -> Self {
        let first_type = types.len();
        Self {
            host,
            arena,
            types,
            first_type,
            inference: TypeInference::default(),
            locals: Vec::new(),
            depth: 0,
            self_components: Vec::new(),
            scripted,
            scripted_reads: Vec::new(),
            self_aspects: Vec::new(),
            own_aspect: None,
            own_index: None,
            quest: false,
            effect: false,
            pure_fn: None,
            imports: None,
            quests: None,
            quest_calls: Vec::new(),
        }
    }

    /// Field `name` of the aspect this function belongs to, on `self`.
    fn build_own_field(
        &mut self,
        loc: TokenLocation,
        name: &str,
    ) -> Result<&'e Expr<'e>, CompilationError> {
        let (Some(aspect), Some(self_index)) = (self.own_aspect.clone(), self.host.self_index)
        else {
            return Err(CompilationError::Internal(
                loc,
                "an aspect field outside an aspect",
            ));
        };
        let owner = self.expr(loc, ExprKind::GlobalRef(self_index), ExprType::Entity);
        self.build_scripted_field(loc, owner, &aspect, name)
    }

    /// Adds the components and scripted aspects this function reads from `self` to `module`'s.
    fn take_self_components(&mut self, module: &mut ScriptModule) {
        for id in self.self_components.drain(..) {
            if !module.self_components.contains(&id) {
                module.self_components.push(id);
            }
        }
        for aspect in self.self_aspects.drain(..) {
            if !module.self_aspects.iter().any(|a| a.key == aspect.key) {
                module.self_aspects.push(aspect);
            }
        }
    }

    /// The scripted aspect in scope whose accessor is `name`, unless an entity has a native
    /// member of that name, which comes first.
    fn scripted_aspect(&self, name: &str) -> Option<&'h Arc<AspectDecl>> {
        let native = self
            .host
            .get_host_type::<Entity>()
            .is_some_and(|entity| entity.get(name).is_some());
        if native {
            return None;
        }
        self.scripted
            .iter()
            .find(|aspect| aspect.accessor.as_deref() == Some(name))
    }

    /// Field `name` of the scripted aspect `aspect` on `entity`.
    fn build_scripted_field(
        &mut self,
        loc: TokenLocation,
        entity: &'e Expr<'e>,
        aspect: &Arc<AspectDecl>,
        name: &str,
    ) -> Result<&'e Expr<'e>, CompilationError> {
        let entity_type = self.type_of(entity);
        if entity_type != ExprType::Entity {
            return Err(CompilationError::NoFields(loc, entity_type));
        }
        let Some(field) = aspect.fields.iter().position(|f| f.name == name) else {
            return Err(CompilationError::UnknownField(
                loc,
                aspect.name.clone(),
                name.into(),
            ));
        };
        let read = match self
            .scripted_reads
            .iter()
            .position(|read| Arc::ptr_eq(read, aspect))
        {
            Some(read) => read,
            None => {
                self.scripted_reads.push(aspect.clone());
                self.scripted_reads.len() - 1
            }
        };
        if let ExprKind::GlobalRef(index) = entity.kind
            && Some(index) == self.host.self_index
            && !self.self_aspects.iter().any(|a| a.key == aspect.key)
        {
            self.self_aspects.push(aspect.clone());
        }
        let typ = ExprType::from_type_info(aspect.fields[field].info);
        Ok(self.expr(loc, ExprKind::ScriptedField(entity, read, field), typ))
    }

    /// Solves the function's types, checks its tree, and returns it.
    fn finish(
        mut self,
        body: &'e Expr<'e>,
        ret: ExprType,
        params: Vec<ExprType>,
    ) -> Result<FunctionBody<'e>, CompilationError> {
        let body_type = self.types.get(body.typ).clone();
        self.inference
            .add_constraint(ret.clone(), body_type, body.location);
        self.inference.solve_constraints()?;
        let inference = &self.inference;
        self.types
            .map_from(self.first_type, |t| inference.substitute(t));
        for local in self.locals.iter_mut() {
            *local = inference.substitute(local);
        }
        check_types(body, self.types)?;
        Ok(FunctionBody {
            body: Some(body),
            params,
            locals: self.locals,
            ret,
        })
    }

    fn expr(&mut self, location: TokenLocation, kind: ExprKind<'e>, typ: ExprType) -> &'e Expr<'e> {
        let typ = self.types.add(typ);
        self.arena.alloc(Expr {
            location,
            kind,
            typ,
        })
    }

    fn type_of(&self, expr: &Expr) -> ExprType {
        self.types.get(expr.typ).clone()
    }

    fn constrain(&mut self, left: ExprType, right: &Expr) {
        let right_type = self.type_of(right);
        self.inference
            .add_constraint(left, right_type, right.location);
    }

    fn build_expr(
        &mut self,
        ast: &ASTNode,
        scope: &Scope,
    ) -> Result<&'e Expr<'e>, CompilationError> {
        if self.depth >= MAX_DEPTH {
            return Err(CompilationError::Unsupported(
                ast.location,
                "expressions nested this deep",
            ));
        }
        self.depth += 1;
        let result = self.build_expr_inner(ast, scope);
        self.depth -= 1;
        result
    }

    fn build_expr_inner(
        &mut self,
        ast: &ASTNode,
        scope: &Scope,
    ) -> Result<&'e Expr<'e>, CompilationError> {
        let loc = ast.location;
        match &ast.kind {
            NodeKind::LitInt(value, suffix) => {
                let typ = match suffix {
                    IntegerSuffix::Unsized if i32::try_from(*value).is_err() => ExprType::I64,
                    IntegerSuffix::Unsized | IntegerSuffix::I32 => ExprType::I32,
                    IntegerSuffix::I64 => ExprType::I64,
                };
                if typ == ExprType::I32 && i32::try_from(*value).is_err() {
                    return Err(CompilationError::Expected(loc, "an i32 in range".into()));
                }
                Ok(self.expr(loc, ExprKind::ConstInteger(*value), typ))
            }

            NodeKind::LitFloat(value, suffix) => {
                let typ = match suffix {
                    FloatSuffix::F32 => ExprType::F32,
                    FloatSuffix::F64 => ExprType::F64,
                };
                Ok(self.expr(loc, ExprKind::ConstFloat(*value), typ))
            }

            NodeKind::LitString(value) => {
                let value = self.arena.alloc_str(value);
                Ok(self.expr(loc, ExprKind::ConstString(value), ExprType::String))
            }

            NodeKind::LitBool(value) => {
                Ok(self.expr(loc, ExprKind::ConstBool(*value), ExprType::Boolean))
            }

            NodeKind::Ident(name) => self.build_ident(loc, name, scope),

            NodeKind::QName(parts) => self.build_qname(loc, parts, scope),

            NodeKind::BinaryExpr { op, lhs, rhs } => {
                let lhs = self.build_expr(lhs, scope)?;
                let rhs = self.build_expr(rhs, scope)?;
                let typ = match op {
                    BinaryOp::LogAnd | BinaryOp::LogOr => {
                        self.constrain(ExprType::Boolean, lhs);
                        self.constrain(ExprType::Boolean, rhs);
                        ExprType::Boolean
                    }
                    BinaryOp::Eq
                    | BinaryOp::Ne
                    | BinaryOp::Lt
                    | BinaryOp::Le
                    | BinaryOp::Gt
                    | BinaryOp::Ge => {
                        // Both sides the same type; the result is a boolean.
                        let operand = self.inference.fresh_typevar();
                        self.constrain(operand.clone(), lhs);
                        self.constrain(operand, rhs);
                        ExprType::Boolean
                    }
                    _ => {
                        // Both sides the same type, which is also the result's.
                        let typ = self.inference.fresh_typevar();
                        self.constrain(typ.clone(), lhs);
                        self.constrain(typ.clone(), rhs);
                        typ
                    }
                };
                Ok(self.expr(loc, ExprKind::BinaryExpr { op: *op, lhs, rhs }, typ))
            }

            NodeKind::UnaryExpr { op, arg } => {
                let arg = self.build_expr(arg, scope)?;
                let typ = match op {
                    UnaryOp::Not => {
                        self.constrain(ExprType::Boolean, arg);
                        ExprType::Boolean
                    }
                    UnaryOp::Neg | UnaryOp::BitNot => self.type_of(arg),
                };
                Ok(self.expr(loc, ExprKind::UnaryExpr { op: *op, arg }, typ))
            }

            NodeKind::Assign { lhs, rhs } => {
                let lhs = self.build_lvalue(lhs, scope)?;
                let rhs = self.build_expr(rhs, scope)?;
                self.constrain(self.type_of(lhs), rhs);
                // Assignments do not chain.
                Ok(self.expr(loc, ExprKind::Assign { lhs, rhs }, ExprType::Void))
            }

            NodeKind::AssignOp { op, lhs, rhs } => {
                let lhs = self.build_lvalue(lhs, scope)?;
                let rhs = self.build_expr(rhs, scope)?;
                self.constrain(self.type_of(lhs), rhs);
                Ok(self.expr(
                    loc,
                    ExprKind::AssignOp { op: *op, lhs, rhs },
                    ExprType::Void,
                ))
            }

            NodeKind::FieldName(base, name) => {
                // `quests.accessor.member`: a fact or an action of a quest.
                if let NodeKind::FieldName(namespace, accessor) = &base.kind
                    && namespace.ident() == Some(NAMESPACE)
                    && let Some(quests) = self.quests
                {
                    return self.build_quest_member(loc, quests, accessor, name);
                }
                // `entity.accessor.field`: a field of a scripted aspect.
                if let NodeKind::FieldName(entity, accessor) = &base.kind
                    && let Some(aspect) = self.scripted_aspect(accessor)
                {
                    let entity = self.build_expr(entity, scope)?;
                    return self.build_scripted_field(loc, entity, aspect, name);
                }
                let base = self.build_expr(base, scope)?;
                self.build_member(loc, base, name)
            }

            NodeKind::FieldIndex(base, index) => {
                let base = self.build_expr(base, scope)?;
                self.build_tuple_field(loc, base, *index)
            }

            NodeKind::ArrayLit(elements) => {
                let mut element_exprs = Vec::with_capacity(elements.len());
                for element in elements.iter() {
                    element_exprs.push(self.build_expr(element, scope)?);
                }
                // The parser takes only non-empty literals; every element has the first's type.
                let Some(first) = element_exprs.first() else {
                    return Err(CompilationError::Internal(loc, "empty array literal"));
                };
                let element_type = self.type_of(first);
                for element in element_exprs.iter().skip(1) {
                    self.constrain(element_type.clone(), element);
                }
                let typ = ExprType::Array(Arc::new(element_type), element_exprs.len());
                let elements = self.arena.alloc_slice_copy(&element_exprs);
                Ok(self.expr(loc, ExprKind::ArrayLit(elements), typ))
            }

            NodeKind::Index(base, index) => {
                let base = self.build_expr(base, scope)?;
                let index = self.build_expr(index, scope)?;
                self.constrain(ExprType::I32, index);
                let element = match self.type_of(base) {
                    ExprType::Array(element, _) => (*element).clone(),
                    ExprType::Infer(_) => return Err(CompilationError::UnresolvedType(loc)),
                    other => return Err(CompilationError::NotIndexable(loc, other)),
                };
                Ok(self.expr(loc, ExprKind::Index(base, index), element))
            }

            NodeKind::Empty => Ok(self.expr(loc, ExprKind::Empty, ExprType::Void)),

            NodeKind::Block(stmts, result) => self.build_block(ast, scope, stmts, result),

            NodeKind::Cast { arg, typ } => {
                let to = resolve_types(scope, typ)?;
                let arg = self.build_expr(arg, scope)?;
                // Whether the conversion is allowed is checked once the argument's type is
                // solved.
                Ok(self.expr(loc, ExprKind::Cast(arg), to))
            }

            NodeKind::Call(func, args) => {
                let func = self.build_expr(func, scope)?;
                let ExprType::Function(fty) = self.type_of(func) else {
                    return Err(CompilationError::NotCallable(loc));
                };
                if fty.params.len() != args.len() {
                    return Err(CompilationError::IncorrectNumberOfArguments(
                        loc,
                        fty.params.len(),
                        args.len(),
                    ));
                }
                let mut arg_exprs = Vec::with_capacity(args.len());
                for (param, arg) in fty.params.iter().zip(args.iter()) {
                    let arg = self.build_expr(arg, scope)?;
                    self.constrain(param.typ.clone(), arg);
                    arg_exprs.push(arg);
                }
                let args = self.arena.alloc_slice_copy(&arg_exprs);
                Ok(self.expr(loc, ExprKind::Call(func, args), fty.ret.clone()))
            }

            NodeKind::If {
                condition,
                then_block,
                else_block,
            } => {
                let condition = self.build_expr(condition, scope)?;
                self.constrain(ExprType::Boolean, condition);
                let then_branch = self.build_expr(then_block, scope)?;
                match else_block {
                    Some(else_block) => {
                        let else_branch = self.build_expr(else_block, scope)?;
                        // Both branches have the same type, which is also the result's.
                        let typ = self.inference.fresh_typevar();
                        self.constrain(typ.clone(), then_branch);
                        self.constrain(typ.clone(), else_branch);
                        Ok(self.expr(
                            loc,
                            ExprKind::If {
                                condition,
                                then_branch,
                                else_branch: Some(else_branch),
                            },
                            typ,
                        ))
                    }
                    None => {
                        // With no else branch, the then branch has no value.
                        self.constrain(ExprType::Void, then_branch);
                        Ok(self.expr(
                            loc,
                            ExprKind::If {
                                condition,
                                then_branch,
                                else_branch: None,
                            },
                            ExprType::Void,
                        ))
                    }
                }
            }

            NodeKind::Decl(_) => Err(CompilationError::ExpectExpression(loc)),

            NodeKind::Module(_) | NodeKind::Import(..) | NodeKind::ArrayType(..) => {
                Err(CompilationError::ExpectExpression(loc))
            }
        }
    }

    fn build_ident(
        &mut self,
        loc: TokenLocation,
        name: &str,
        scope: &Scope,
    ) -> Result<&'e Expr<'e>, CompilationError> {
        let Some((scope_type, decl)) = scope.lookup(name) else {
            return Err(match (name, self.quests) {
                (NAMESPACE, Some(_)) => CompilationError::Expected(
                    loc,
                    "a quest's fact or action, as quests.name.fact".into(),
                ),
                (NAMESPACE, None) => CompilationError::Unsupported(loc, QUESTS_ELSEWHERE),
                _ => CompilationError::UnknownSymbol(loc, name.to_string()),
            });
        };
        if let DeclKind::Function { effect_only, .. }
        | DeclKind::ImportedFunction { effect_only, .. } = decl.kind
        {
            self.check_callable(loc, name, effect_only)?;
        }
        let kind = match (&decl.kind, scope_type) {
            (DeclKind::Function { index, .. }, ScopeType::Host) => {
                ExprKind::HostFunctionRef(*index)
            }
            // In an aspect's scope, its action.
            (DeclKind::Function { index, .. }, ScopeType::Module | ScopeType::Aspect) => {
                ExprKind::ScriptFunctionRef(*index)
            }
            (DeclKind::Function { .. }, _) => {
                return Err(CompilationError::Internal(loc, "function in a local scope"));
            }
            (DeclKind::ImportedFunction { import, index, .. }, _) => {
                ExprKind::ImportedFunctionRef(*import, *index)
            }
            (DeclKind::Local { index, .. }, _) => ExprKind::LocalRef(*index),
            (DeclKind::Global { index, .. }, _) => {
                if self.quest && Some(*index) == self.host.self_index {
                    return Err(CompilationError::SelfInQuest(loc));
                }
                ExprKind::GlobalRef(*index)
            }
            (DeclKind::Derived { index }, _) => return self.build_derived(loc, name, *index),
            (DeclKind::Stage(stage), _) => ExprKind::ConstInteger(stage.0.into()),
            (DeclKind::Setting(location), _) => {
                ExprKind::ConstString(self.arena.alloc_str(location))
            }
            (DeclKind::Param { index }, _) => ExprKind::ParamRef(*index),
            (
                DeclKind::NativeType { .. }
                | DeclKind::TypeAlias
                | DeclKind::ImportedTask { .. }
                | DeclKind::ImportedAspect { .. },
                _,
            ) => {
                return Err(CompilationError::TypeAsValue(loc, name.into()));
            }
            (DeclKind::AspectField, _) => return self.build_own_field(loc, name),
        };
        Ok(self.expr(loc, kind, decl.typ.clone()))
    }

    /// The value of the fact `name`, function `index`, of this function's owner: a call of it.
    ///
    /// A fact may use only those declared above it, whose indices are lower, so no facts can call
    /// each other in a circle. Every other function's index is higher than any fact's.
    fn build_derived(
        &mut self,
        loc: TokenLocation,
        name: &str,
        index: usize,
    ) -> Result<&'e Expr<'e>, CompilationError> {
        if self.own_index.is_some_and(|own| index >= own) {
            return Err(CompilationError::DerivedOutOfOrder(loc, name.into()));
        }
        let typ = ExprType::Function(Arc::new(FunctionType {
            params: Vec::new(),
            ret: ExprType::Boolean,
        }));
        let function = self.expr(loc, ExprKind::ScriptFunctionRef(index), typ);
        Ok(self.expr(loc, ExprKind::Call(function, &[]), ExprType::Boolean))
    }

    /// Member `name` of the quest `accessor`, one of `quests`: the value of a fact, which is a call
    /// of it, or an action, to be called.
    fn build_quest_member(
        &mut self,
        loc: TokenLocation,
        quests: &[Arc<QuestDecl>],
        accessor: &str,
        name: &str,
    ) -> Result<&'e Expr<'e>, CompilationError> {
        let member_loc = loc.last(name.len());
        let member = quests
            .iter()
            .find(|quest| quest.accessor == accessor)
            .ok_or(CompilationError::Internal(loc, "an unresolved quest"))?
            .state
            .members
            .iter()
            .find(|member| member.name == name)
            .ok_or_else(|| {
                CompilationError::UnknownQuestMember(member_loc, accessor.into(), name.into())
            })?;
        let kind = member.kind;
        self.check_callable(member_loc, name, kind == MemberKind::Action)?;
        let call = QuestCall {
            quest: accessor.into(),
            member: name.into(),
            kind,
        };
        let index = match self.quest_calls.iter().position(|seen| *seen == call) {
            Some(index) => index,
            None => {
                self.quest_calls.push(call);
                self.quest_calls.len() - 1
            }
        };
        let ret = match kind {
            MemberKind::Derived => ExprType::Boolean,
            MemberKind::Action => ExprType::Void,
        };
        let typ = ExprType::Function(Arc::new(FunctionType {
            params: Vec::new(),
            ret: ret.clone(),
        }));
        let function = self.expr(loc, ExprKind::QuestMemberRef(index), typ);
        Ok(match kind {
            MemberKind::Derived => self.expr(loc, ExprKind::Call(function, &[]), ret),
            MemberKind::Action => function,
        })
    }

    /// Refuses `name`, a host command or an action if it is `effect_only`, outside an effect.
    fn check_callable(
        &self,
        loc: TokenLocation,
        name: &str,
        effect_only: bool,
    ) -> Result<(), CompilationError> {
        if effect_only && !self.effect {
            return Err(CompilationError::CallOutsideEffect(
                loc,
                name.into(),
                self.purity_hint(),
            ));
        }
        Ok(())
    }

    /// What an error about an effect in a `fn` adds, to teach that it is a pure function. Empty in
    /// a formula.
    fn purity_hint(&self) -> String {
        self.pure_fn.map_or_else(String::new, |name| {
            format!(
                ": {name} is a pure function; declare it an `action` to let it change the world"
            )
        })
    }

    fn build_qname(
        &mut self,
        loc: TokenLocation,
        parts: &[&ASTNode],
        scope: &Scope,
    ) -> Result<&'e Expr<'e>, CompilationError> {
        if let Some(imports) = self.imports
            && let Some((import, module, member)) = imports.through_namespace(parts)
        {
            return self.build_imported(loc, import, module, &member);
        }
        let [head, member] = parts else {
            return Err(CompilationError::Unsupported(
                loc,
                "names with more than two parts",
            ));
        };
        let (NodeKind::Ident(head_name), NodeKind::Ident(member_name)) = (&head.kind, &member.kind)
        else {
            return Err(CompilationError::Internal(loc, "qualified name parts"));
        };
        let Some((_, decl)) = scope.lookup(head_name) else {
            return Err(CompilationError::UnknownSymbol(
                head.location,
                head_name.to_string(),
            ));
        };
        let DeclKind::NativeType { id } = decl.kind else {
            return Err(CompilationError::NoMembers(
                head.location,
                (*head_name).into(),
            ));
        };
        let member_decl = self
            .host
            .get_host_type_by_id(id)
            .and_then(|host_type| host_type.get(member_name))
            .ok_or_else(|| {
                CompilationError::UnknownField(loc, (*head_name).into(), (*member_name).into())
            })?;
        match member_decl.kind {
            DeclKind::Function { index, .. } => Ok(self.expr(
                loc,
                ExprKind::HostFunctionRef(index),
                member_decl.typ.clone(),
            )),
            _ => Err(CompilationError::UnknownField(
                loc,
                (*head_name).into(),
                (*member_name).into(),
            )),
        }
    }

    /// The function `name` of `module`, the import `import`, named through a namespace.
    fn build_imported(
        &mut self,
        loc: TokenLocation,
        import: usize,
        module: &ScriptModule,
        name: &str,
    ) -> Result<&'e Expr<'e>, CompilationError> {
        let Some(decl) = module.module_decls.get(name) else {
            return Err(CompilationError::UnknownSymbol(loc, name.to_string()));
        };
        let DeclKind::Function { index, effect_only } = decl.kind else {
            return Err(CompilationError::UnknownSymbol(loc, name.to_string()));
        };
        if decl.visibility != DeclVisibility::Public {
            return Err(CompilationError::PrivateImport(loc, name.into()));
        }
        self.check_callable(loc, name, effect_only)?;
        Ok(self.expr(
            loc,
            ExprKind::ImportedFunctionRef(import, index),
            decl.typ.clone(),
        ))
    }

    /// A member of a value: a host type's property or method, or a reflected struct's field.
    fn build_member(
        &mut self,
        loc: TokenLocation,
        base: &'e Expr<'e>,
        name: &str,
    ) -> Result<&'e Expr<'e>, CompilationError> {
        let base_type = self.type_of(base);
        let host_type: Option<&HostType> = match &base_type {
            ExprType::Entity => self.host.get_host_type::<Entity>(),
            ExprType::String => self.host.get_host_type::<String>(),
            ExprType::Reflected(type_info) => self.host.get_host_type_by_id(type_info.type_id()),
            _ => return Err(CompilationError::NoFields(loc, base_type)),
        };
        if let Some(member) = host_type.and_then(|host_type| host_type.get(name)) {
            let kind = match member.kind {
                DeclKind::Global { index, .. } => {
                    if let ExprKind::GlobalRef(base_index) = &base.kind
                        && Some(*base_index) == self.host.self_index
                        && let Some(&id) = self.host.component_members.get(&index)
                        && !self.self_components.contains(&id)
                    {
                        self.self_components.push(id);
                    }
                    ExprKind::NativeProp(base, index)
                }
                DeclKind::Function { index, .. } => ExprKind::HostMethodRef(base, index),
                _ => return Err(CompilationError::Internal(loc, "host type member")),
            };
            return Ok(self.expr(loc, kind, member.typ.clone()));
        }

        if base_type == ExprType::Entity {
            if self.scripted_aspect(name).is_some() {
                return Err(CompilationError::Unsupported(
                    loc,
                    "a scripted aspect as a value; read one of its fields",
                ));
            }
            if let Some(aspect) = self.scripted.iter().find(|a| a.accessor.is_none()) {
                return Err(CompilationError::NoAccessor(
                    loc,
                    name.into(),
                    aspect.name.clone(),
                ));
            }
        }

        let unknown =
            || CompilationError::UnknownField(loc, base_type.to_string().into(), name.into());
        match &base_type {
            ExprType::Reflected(TypeInfo::Struct(info)) => {
                let (Some(field), Some(index)) = (info.field(name), info.index_of(name)) else {
                    return Err(unknown());
                };
                let Some(field_info) = field.type_info() else {
                    return Err(CompilationError::Unsupported(loc, "fields of this type"));
                };
                Ok(self.expr(
                    loc,
                    ExprKind::Field(base, index),
                    ExprType::from_type_info(field_info),
                ))
            }
            ExprType::Reflected(TypeInfo::Enum(_)) => Err(CompilationError::Unsupported(
                loc,
                "fields of an enum; the host wraps enums",
            )),
            ExprType::Reflected(TypeInfo::TupleStruct(_) | TypeInfo::Tuple(_)) => Err(unknown()),
            ExprType::Reflected(_) => Err(CompilationError::NoFields(loc, base_type)),
            _ => Err(unknown()),
        }
    }

    /// Field `index` of a tuple struct or tuple: `v.0`.
    fn build_tuple_field(
        &mut self,
        loc: TokenLocation,
        base: &'e Expr<'e>,
        index: usize,
    ) -> Result<&'e Expr<'e>, CompilationError> {
        let base_type = self.type_of(base);
        let field = match &base_type {
            ExprType::Reflected(TypeInfo::TupleStruct(info)) => info.field_at(index),
            ExprType::Reflected(TypeInfo::Tuple(info)) => info.field_at(index),
            _ => return Err(CompilationError::NoFields(loc, base_type)),
        };
        let Some(field) = field else {
            return Err(CompilationError::UnknownField(
                loc,
                base_type.to_string().into(),
                index.to_string().into(),
            ));
        };
        let Some(field_info) = field.type_info() else {
            return Err(CompilationError::Unsupported(loc, "fields of this type"));
        };
        Ok(self.expr(
            loc,
            ExprKind::Field(base, index),
            ExprType::from_type_info(field_info),
        ))
    }

    /// The target of an assignment: a mutable local, or in an effect, a state field of its
    /// aspect of one slot, named bare, or a field of one slot of a component the host lets
    /// scripts write, as `self.door.open` (D105).
    fn build_lvalue(
        &mut self,
        ast: &ASTNode,
        scope: &Scope,
    ) -> Result<&'e Expr<'e>, CompilationError> {
        let loc = ast.location;
        if let NodeKind::FieldName(base, field) = &ast.kind
            && let NodeKind::FieldName(_, accessor) = &base.kind
            && self.scripted_aspect(accessor).is_none()
        {
            let component = self.build_expr(base, scope)?;
            let ExprKind::NativeProp(_, member) = component.kind else {
                return Err(CompilationError::InvalidAssignmentTarget(loc));
            };
            if !self.host.is_component(member) {
                return Err(CompilationError::InvalidAssignmentTarget(loc));
            }
            if !self.host.is_writable_component(member) {
                return Err(CompilationError::NotWritable(loc, (*accessor).into()));
            }
            if !self.effect {
                return Err(CompilationError::WriteOutsideEffect(
                    loc,
                    (*field).into(),
                    self.purity_hint(),
                ));
            }
            let target = self.build_member(loc, component, field)?;
            if !one_slot(&self.type_of(target)) {
                return Err(CompilationError::Unsupported(
                    loc,
                    "writes to fields of this type",
                ));
            }
            return Ok(target);
        }
        let NodeKind::Ident(name) = &ast.kind else {
            return Err(CompilationError::InvalidAssignmentTarget(loc));
        };
        match scope.lookup(name).map(|(_, decl)| &decl.kind) {
            Some(DeclKind::Local {
                is_const: false, ..
            }) => self.build_ident(loc, name, scope),
            Some(DeclKind::AspectField) => {
                let field = self
                    .own_aspect
                    .as_ref()
                    .and_then(|aspect| aspect.field(name))
                    .ok_or(CompilationError::Internal(
                        loc,
                        "an aspect field outside an aspect",
                    ))?;
                if !self.effect {
                    return Err(CompilationError::WriteOutsideEffect(
                        loc,
                        (*name).into(),
                        self.purity_hint(),
                    ));
                }
                if !field.is_state {
                    return Err(CompilationError::WriteToConfig(loc, (*name).into()));
                }
                if !one_slot(&ExprType::from_type_info(field.info)) {
                    return Err(CompilationError::Unsupported(
                        loc,
                        "writes to fields of this type",
                    ));
                }
                self.build_own_field(loc, name)
            }
            _ => Err(CompilationError::InvalidAssignmentTarget(loc)),
        }
    }

    fn build_block(
        &mut self,
        ast: &ASTNode,
        scope: &Scope,
        stmts: &[&ASTNode],
        result: &Option<&ASTNode>,
    ) -> Result<&'e Expr<'e>, CompilationError> {
        let mut block_decls = DeclTable::default();
        let mut stmt_exprs = Vec::with_capacity(stmts.len());
        for stmt in stmts {
            stmt_exprs.push(self.build_stmt(stmt, scope, &mut block_decls)?);
        }
        let result_expr = match result {
            Some(result) => Some(self.build_stmt(result, scope, &mut block_decls)?),
            None => None,
        };
        let (typ, location) = match result_expr {
            Some(expr) => (self.type_of(expr), expr.location),
            None => (ExprType::Void, ast.location),
        };
        let stmts = self.arena.alloc_slice_copy(&stmt_exprs);
        Ok(self.expr(location, ExprKind::Block(stmts, result_expr), typ))
    }

    fn build_stmt(
        &mut self,
        ast: &ASTNode,
        parent_scope: &Scope,
        block_decls: &mut DeclTable,
    ) -> Result<&'e Expr<'e>, CompilationError> {
        let loc = ast.location;
        let NodeKind::Decl(decl) = &ast.kind else {
            let block_scope = Scope {
                parent: Some(parent_scope),
                scope_type: ScopeType::Local,
                decls: block_decls,
            };
            return self.build_expr(ast, &block_scope);
        };
        let ASTDecl::Let {
            name,
            typ,
            value,
            is_const,
            visibility,
        } = decl
        else {
            return Err(CompilationError::Unsupported(
                loc,
                "declarations inside a block",
            ));
        };
        let Some(value) = value else {
            return Err(CompilationError::Expected(loc, "an initial value".into()));
        };
        if *name == NAMESPACE && self.quests.is_some() {
            return Err(CompilationError::NameRedefinition(loc, (*name).into()));
        }

        // The initializer sees the block's earlier locals, not the one it declares.
        let (typ, init) = {
            let block_scope = Scope {
                parent: Some(parent_scope),
                scope_type: ScopeType::Local,
                decls: block_decls,
            };
            let init = self.build_expr(value, &block_scope)?;
            let typ = match typ {
                Some(typ) => {
                    let typ = resolve_types(&block_scope, typ)?;
                    self.constrain(typ.clone(), init);
                    typ
                }
                None => self.type_of(init),
            };
            (typ, init)
        };

        let local_index = self.locals.len();
        self.locals.push(typ.clone());
        block_decls.insert(
            SmolStr::new(name),
            Decl {
                location: loc,
                visibility: *visibility,
                typ: typ.clone(),
                kind: DeclKind::Local {
                    is_const: *is_const,
                    index: local_index,
                },
            },
        );
        let lhs = self.expr(loc, ExprKind::LocalRef(local_index), typ);
        Ok(self.expr(loc, ExprKind::Assign { lhs, rhs: init }, ExprType::Void))
    }
}

/// The scripted aspects `module`'s code reads by accessor: those it declares, then those it
/// imports.
fn in_scope(module: &ScriptModule) -> Vec<Arc<AspectDecl>> {
    module
        .aspects
        .iter()
        .chain(module.imported_aspects.iter())
        .cloned()
        .collect()
}

/// Whether a value of `typ` takes one slot, which is what an effect's write to a field carries.
fn one_slot(typ: &ExprType) -> bool {
    matches!(
        typ,
        ExprType::Boolean
            | ExprType::I32
            | ExprType::I64
            | ExprType::F32
            | ExprType::F64
            | ExprType::Entity
            | ExprType::Stage
            | ExprType::String
    )
}
