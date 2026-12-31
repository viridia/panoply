//! A module's imports: their paths resolved to modules, and the names they bind
//! ([saga.md](../../../../docs/saga.md), Modules).

use core::ops::ControlFlow;
use std::sync::Arc;

use bevy::platform::collections::{HashMap, HashSet};
use smol_str::SmolStr;

use super::decl::{Decl, DeclKind, DeclVisibility};
use crate::{
    ScriptModule,
    compiler::{CompilationError, ModuleResolver},
    quest::{NAMESPACE, QuestDecl},
    syntax::{
        ast::{ASTDecl, ASTNode, NodeKind},
        location::TokenLocation,
        visit::{Visit, walk},
    },
};

/// Loads the modules `ast`'s imports name, and binds the names they import in `module`.
///
/// `import a::b::{c, d};` binds `c` and `d`, declarations of `a/b.saga`. `import a::b::c;` binds
/// `c`, which its uses decide: a module named through it (`c::f`) makes it the module
/// `a/b/c.saga`, and otherwise it is the declaration `c` of `a/b.saga`.
///
/// # How
///
/// This runs between parsing and building the typed tree, so every name an import binds is in
/// place before anything looks one up. In order:
///
/// 1. **Decide each bare import.** WESL lets a bare import's uses decide whether it names a module
///    or a declaration. A module is always used qualified, as the head of `c::f`, so one pass
///    over the whole tree ([`qualified_heads`]) collects every head, and a bare import whose name
///    is among them is a module. Every other bare import is a declaration. Nothing is loaded to
///    find out, so there is no probing, and a wrong guess is an ordinary error: the declaration
///    is missing from `a/b.saga`, or `c::f` is no member of `c`.
/// 2. **Load each module once.** Each import's segments become a package and an asset path
///    ([`module_file`]), and the resolver compiles that module, itself resolving its own imports
///    first. Two imports of one module share it: `loaded` holds the paths, in the order of
///    `module.imports`, so a path's position there is its import index.
/// 3. **Bind the names.** A namespace goes into `module.namespaces`, kept apart from the
///    declarations since WESL keeps modules and declarations in separate namespaces. An item
///    goes into `module.module_decls` as an `Imported*` declaration holding its import index
///    ([`bind`]), where the builder's ordinary lookups find it. A name already bound, by another
///    import here, is a redefinition; the module's own declarations, added after, check against
///    these the same way.
///
/// Cycles are the resolver's to find, since only it sees the chain of modules loading.
pub(crate) async fn resolve_imports(
    module: &mut ScriptModule,
    ast: &ASTNode<'_>,
    resolver: &mut impl ModuleResolver,
) -> Result<(), CompilationError> {
    let NodeKind::Module(ast_decls) = &ast.kind else {
        return Err(CompilationError::Internal(ast.location, "module root"));
    };
    let imports: Vec<_> = ast_decls
        .iter()
        .filter_map(|decl| match decl.kind {
            NodeKind::Import(path, items) => Some((decl.location, path, items)),
            _ => None,
        })
        .collect();
    if imports.is_empty() {
        return Ok(());
    }
    let qualified = qualified_heads(ast);
    // Each module once, however many imports name it.
    let mut loaded: Vec<(Option<String>, String)> = Vec::new();
    for (location, path, items) in imports {
        // The module's segments, the declarations to bind from it, and the namespace to bind it
        // as: a braced import's whole path is the module; a bare one's is the module if its
        // last segment heads a qualified name, and otherwise the module is the path without it.
        let (module_segments, names, namespace) = match (items, path.split_last()) {
            (_, None) => return Err(CompilationError::Internal(location, "empty import")),
            ([], Some((last, _))) if qualified.contains(last) => (path, &[][..], Some(*last)),
            ([], Some((last, prefix))) => (prefix, core::slice::from_ref(last), None),
            (items, _) => (path, items, None),
        };
        let (package, file) = module_file(&module.path, module_segments, location)?;
        let index = match loaded.iter().position(|l| l.0 == package && l.1 == file) {
            Some(index) => index,
            None => {
                let imported = resolver
                    .resolve(location, package.as_deref(), &file)
                    .await?;
                module.imports.push(imported);
                loaded.push((package, file));
                loaded.len() - 1
            }
        };
        let imported = module.imports[index].clone();
        if let Some(name) = namespace {
            if module.namespaces.insert(name.into(), index).is_some() {
                return Err(CompilationError::NameRedefinition(location, name.into()));
            }
            // A namespace's aspects are all in scope for reading by accessor, since accessors
            // (`self.lock`) are never qualified.
            add_aspects(module, imported.aspects());
            continue;
        }
        for name in names {
            let decl = bind(module, &imported, index, location, path, name)?;
            if module.module_decls.contains_key(*name) {
                return Err(CompilationError::NameRedefinition(location, (*name).into()));
            }
            module.module_decls.insert((*name).into(), decl);
        }
    }
    Ok(())
}

/// Loads the modules that `ast`, a formula or effect embedded in an asset, names in full, having no
/// imports: `package::a::b` for a call of `package::a::b::f()`. Each is a namespace of `module` under
/// its whole path. A name of two parts is a native type's (`Vec3::new`), since a module's path has
/// at least two of its own.
pub(crate) async fn resolve_full_names(
    module: &mut ScriptModule,
    ast: &ASTNode<'_>,
    resolver: &mut impl ModuleResolver,
) -> Result<(), CompilationError> {
    let mut names: Vec<(TokenLocation, Vec<&str>)> = Vec::new();
    walk(ast, |visit| {
        if let Visit::Node(ASTNode {
            kind: NodeKind::QName(parts),
            location,
        }) = visit
            && let Some((_, path)) = parts.split_last()
            && path.len() >= 2
        {
            names.push((*location, path.iter().filter_map(|p| p.ident()).collect()));
        }
        ControlFlow::<()>::Continue(())
    });
    for (location, segments) in names {
        let name = SmolStr::from(segments.join("::"));
        if module.namespaces.contains_key(&name) {
            continue;
        }
        let (package, file) = module_file(&module.path, &segments, location)?;
        let imported = resolver
            .resolve(location, package.as_deref(), &file)
            .await?;
        module.namespaces.insert(name, module.imports.len());
        module.imports.push(imported);
    }
    Ok(())
}

/// The quests `ast`, a module, or a formula or effect embedded in an asset, names as `quests.name`,
/// each once. They are declarations to check its uses against, and become no part of its module.
///
/// Those a module's own quests name are left out, since a quest may name none: the builder refuses
/// them there.
pub(crate) async fn resolve_quests(
    ast: &ASTNode<'_>,
    resolver: &mut impl ModuleResolver,
) -> Result<Vec<Arc<QuestDecl>>, CompilationError> {
    let mut names: Vec<(TokenLocation, &str)> = Vec::new();
    let mut collect = |root| {
        walk(root, |visit| {
            if let Visit::Node(ASTNode {
                kind: NodeKind::FieldName(base, name),
                location,
            }) = visit
                && base.ident() == Some(NAMESPACE)
                && !names.iter().any(|(_, seen)| seen == name)
            {
                names.push((location.last(name.len()), *name));
            }
            ControlFlow::<()>::Continue(())
        });
    };
    if let NodeKind::Module(decls) = &ast.kind {
        decls
            .iter()
            .filter(|decl| !matches!(decl.kind, NodeKind::Decl(ASTDecl::Quest { .. })))
            .for_each(|decl| collect(decl));
    } else {
        collect(ast);
    }
    let mut quests = Vec::with_capacity(names.len());
    for (location, name) in names {
        quests.push(resolver.quest(location, name).await?);
    }
    Ok(quests)
}

/// The declaration `name` of `imported`, the importer's import `index`, as `module` binds it.
///
/// A name is looked for as a function, then a task, then an aspect. One module cannot declare
/// two of these with one name, except a function and a task, which the order settles in the
/// function's favour. Functions and tasks must be `pub`. Aspects need not be: exemplars name any
/// aspect by its key already, so hiding one from modules would hide nothing.
///
/// An imported function's reads from `self` become the importer's, so that an exemplar using the
/// importer is checked for the aspects they need. The lists are the imported module's whole lists,
/// not the function's own, since modules keep them per module; a module whose helpers read `self`
/// may make an importer require more than the helper it calls needs.
fn bind(
    module: &mut ScriptModule,
    imported: &Arc<ScriptModule>,
    index: usize,
    location: TokenLocation,
    path: &[&str],
    name: &str,
) -> Result<Decl, CompilationError> {
    let private = || CompilationError::PrivateImport(location, name.into());
    let decl = |kind| Decl {
        location,
        visibility: DeclVisibility::Private,
        typ: super::types::ExprType::None,
        kind,
    };
    if let Some(found) = imported.module_decls.get(name)
        && let DeclKind::Function {
            index: function,
            effect_only,
        } = found.kind
    {
        if found.visibility != DeclVisibility::Public {
            return Err(private());
        }
        // Its code may read from `self`, which the importer's owner must then have.
        for id in imported.self_components.iter() {
            if !module.self_components.contains(id) {
                module.self_components.push(*id);
            }
        }
        for aspect in imported.self_aspects.iter() {
            if !module.self_aspects.iter().any(|a| a.key == aspect.key) {
                module.self_aspects.push(aspect.clone());
            }
        }
        return Ok(Decl {
            typ: found.typ.clone(),
            ..decl(DeclKind::ImportedFunction {
                import: index,
                index: function,
                effect_only,
            })
        });
    }
    if let Some((_, visibility)) = imported.tasks.iter().find(|(task, _)| task == name) {
        if *visibility != DeclVisibility::Public {
            return Err(private());
        }
        return Ok(decl(DeclKind::ImportedTask { import: index }));
    }
    if let Some(aspect) = imported.aspects().iter().find(|a| a.name == name) {
        add_aspects(module, core::slice::from_ref(aspect));
        return Ok(decl(DeclKind::ImportedAspect { import: index }));
    }
    Err(CompilationError::UnresolvedImport(
        location,
        format!("{}::{name}", path.join("::")),
        String::new(),
    ))
}

fn add_aspects(module: &mut ScriptModule, aspects: &[Arc<crate::scripted::AspectDecl>]) {
    for aspect in aspects {
        if !module.imported_aspects.iter().any(|a| a.key == aspect.key) {
            module.imported_aspects.push(aspect.clone());
        }
    }
}

/// The package and asset path of the module `segments` names, imported by the module at
/// `importer`: `package::a::b` is `a/b.saga` in the importer's package, each `super::` the
/// importer's directory and then each one above it, and any other first segment a package.
pub(crate) fn module_file(
    importer: &str,
    segments: &[&str],
    location: TokenLocation,
) -> Result<(Option<String>, String), CompilationError> {
    let unresolved =
        || CompilationError::UnresolvedImport(location, segments.join("::"), String::new());
    let (package, rest, dir): (Option<String>, &[&str], Vec<&str>) = match segments {
        ["package", rest @ ..] => (None, rest, Vec::new()),
        ["super", ..] => {
            // The importer's own path, its asset source left out.
            let own = importer
                .split_once("://")
                .map_or(importer, |(_, path)| path);
            let mut dir: Vec<&str> = own.split('/').collect();
            dir.pop();
            let supers = segments.iter().take_while(|s| **s == "super").count();
            for _ in 1..supers {
                dir.pop().ok_or_else(unresolved)?;
            }
            (None, &segments[supers..], dir)
        }
        [package, rest @ ..] => (Some(package.to_string()), rest, Vec::new()),
        [] => return Err(unresolved()),
    };
    if rest.is_empty() {
        return Err(unresolved());
    }
    let mut file: Vec<&str> = dir;
    file.extend_from_slice(rest);
    Ok((package, format!("{}.saga", file.join("/"))))
}

/// The modules whose tasks `module` may expand: those it imports that declare tasks, and those
/// they import in turn, each once.
///
/// A task is expanded from its AST where it is used, and the AST of an imported module's task is
/// gone once that module compiled, so the importer parses the module's source again
/// ([`crate::sema::goals::TaskScopes`]). An imported task may use tasks its own module imports,
/// so the walk goes through every import transitively. Imports form no cycle, so it ends.
pub(crate) fn modules_with_tasks(module: &ScriptModule) -> Vec<Arc<ScriptModule>> {
    let mut found: Vec<Arc<ScriptModule>> = Vec::new();
    let mut pending: Vec<&Arc<ScriptModule>> = module.imports.iter().collect();
    while let Some(next) = pending.pop() {
        if found.iter().any(|m| Arc::ptr_eq(m, next)) {
            continue;
        }
        if !next.tasks.is_empty() {
            found.push(next.clone());
        }
        pending.extend(next.imports.iter());
    }
    found
}

/// The names that head a qualified name anywhere in `ast`: `b` in `b::f(x)`, in the goal node
/// `b::Chop { }`, and in `#[require(b::Lock)]`. A bare import whose name is among them is a
/// module (see [`resolve_imports`]).
///
/// A native type's name heads qualified names too (`Vec3::new`), and lands here with the rest;
/// that is harmless, since only the names bare imports bind are looked up in the set, and an
/// import binding a native type's name is an error of its own.
fn qualified_heads<'a>(ast: &'a ASTNode<'a>) -> HashSet<&'a str> {
    let mut heads = HashSet::default();
    walk(ast, |visit| {
        match visit {
            Visit::Node(ASTNode {
                kind: NodeKind::QName(parts),
                ..
            }) => {
                if let Some(ASTNode {
                    kind: NodeKind::Ident(head),
                    ..
                }) = parts.first()
                {
                    heads.insert(*head);
                }
            }
            Visit::Goal(goal) => heads.extend(goal.namespace),
            Visit::Node(_) => {}
        }
        ControlFlow::<()>::Continue(())
    });
    heads
}

/// The modules a module imports as namespaces, apart from the module, so that its functions'
/// builders can look through them while the module itself is borrowed to be filled in.
#[derive(Default)]
pub(crate) struct ImportedModules {
    namespaces: HashMap<SmolStr, usize>,
    modules: Vec<Arc<ScriptModule>>,
}

impl ImportedModules {
    pub(crate) fn of(module: &ScriptModule) -> Self {
        Self {
            namespaces: module.namespaces.clone(),
            modules: module.imports.clone(),
        }
    }

    /// What the qualified name `parts` names through a namespace: the import's index, its
    /// module, and the member's name. `None` if `parts` is not `namespace::member`, the namespace a
    /// single name in a module, and a module's whole path in a formula embedded in an asset.
    pub(crate) fn through_namespace(
        &self,
        parts: &[&ASTNode],
    ) -> Option<(usize, &ScriptModule, SmolStr)> {
        let (member, path) = parts.split_last()?;
        let path: Vec<&str> = path.iter().filter_map(|part| part.ident()).collect();
        let index = *self.namespaces.get(path.join("::").as_str())?;
        Some((index, &self.modules[index], member.ident()?.into()))
    }
}
