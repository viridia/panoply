//! Compiling a module or a formula, and the errors it reports.

use std::sync::Arc;

use bumpalo::Bump;
use peg::{error::ParseError, str::LineCol};
use smol_str::SmolStr;
use thiserror::Error;

use crate::{
    ScriptModule,
    codegen::emit::gen_code,
    host::HostState,
    quest::QuestDecl,
    scripted::AspectDecl,
    sema::{
        build::{FormulaNames, ModuleNames, build_formula_exprs, build_module_exprs},
        goals::TaskScopes,
        imports::{modules_with_tasks, resolve_full_names, resolve_imports, resolve_quests},
        types::ExprType,
    },
    syntax::{
        location::TokenLocation,
        oper::{BinaryOp, UnaryOp},
        parser::formula_parser,
    },
};

#[derive(Debug, Error)]
pub enum CompilationError {
    #[error("Expression expected")]
    ExpectExpression(TokenLocation),
    #[error("Declaration expected")]
    ExpectDeclaration(TokenLocation),
    #[error("Statement expected")]
    ExpectStatement(TokenLocation),
    #[error("Semicolon expected")]
    ExpectSemi(TokenLocation),
    #[error("Expected {1}")]
    Expected(TokenLocation, SmolStr),
    #[error("Cannot assign type {2} to {1}")]
    MismatchedTypes(TokenLocation, ExprType, ExprType),
    #[error("Cannot convert type from {2} to {1}")]
    InvalidCast(TokenLocation, ExprType, ExprType),
    #[error("Call expression requires function")]
    NotCallable(TokenLocation),
    #[error("Function expects {1} arguments, got {2}")]
    IncorrectNumberOfArguments(TokenLocation, usize, usize),
    #[error("Recursive type: {1}")]
    RecursiveType(TokenLocation, ExprType),
    #[error("Cannot infer the type of this expression")]
    UnresolvedType(TokenLocation),
    #[error("Unknown type: {1}")]
    UnknownType(TokenLocation, SmolStr),
    #[error("Unknown field: {1}.{2}")]
    UnknownField(TokenLocation, SmolStr, SmolStr),
    #[error("Type {1} does not have fields")]
    NoFields(TokenLocation, ExprType),
    #[error("Type {1} cannot be indexed")]
    NotIndexable(TokenLocation, ExprType),
    #[error("'{1}' has no members")]
    NoMembers(TokenLocation, SmolStr),
    #[error("Can't find the name '{1}' in this scope")]
    UnknownSymbol(TokenLocation, String),
    #[error("'{1}' is a type, not a value")]
    TypeAsValue(TokenLocation, SmolStr),
    #[error("Invalid types for binary operator {1}: {2} and {3}")]
    InvalidBinaryOpType(TokenLocation, BinaryOp, ExprType, ExprType),
    #[error("Invalid type for unary operator {1:?}: {2}")]
    InvalidUnaryOpType(TokenLocation, UnaryOp, ExprType),
    #[error("Cannot assign to this expression")]
    InvalidAssignmentTarget(TokenLocation),
    #[error("Function redefinition: {1}")]
    FunctionRedefinition(TokenLocation, String),
    #[error("Name redefinition: {1}")]
    NameRedefinition(TokenLocation, String),
    /// An import names no module, or nothing the module declares; or the module failed to
    /// load, which the message says.
    #[error("Cannot import '{1}'{2}")]
    UnresolvedImport(TokenLocation, String, String),
    /// An import of a declaration its module does not make `pub`.
    #[error("'{1}' is private to its module")]
    PrivateImport(TokenLocation, String),
    /// Modules that import each other, the chain of their paths.
    #[error("Import cycle: {1}")]
    ImportCycle(TokenLocation, String),
    /// An error within an imported task's expansion, located at the task's use, with the error
    /// located in the task's own module.
    #[error("In task {1}: {2}")]
    InTask(TokenLocation, SmolStr, String),
    #[error("Not supported yet: {1}")]
    Unsupported(TokenLocation, &'static str),
    #[error("Unknown attribute: #[{1}]")]
    UnknownAttribute(TokenLocation, SmolStr),
    /// No accessor matches a name read from an entity, and a scripted aspect in scope has none.
    #[error("Unknown field: Entity.{1}; {2} has no #[accessor]")]
    NoAccessor(TokenLocation, SmolStr, SmolStr),
    /// A field's default is not a literal of the field's type.
    #[error("The default of {1} must be a literal of type {2}")]
    InvalidDefault(TokenLocation, SmolStr, ExprType),
    /// An interaction sets a field the host's interaction type lacks.
    #[error("Interactions have no field {1}")]
    UnknownInteractionField(TokenLocation, SmolStr),
    /// A constant field of an interaction is not a literal of its type.
    #[error("{1} must be a literal of type {2}")]
    NotALiteral(TokenLocation, SmolStr, ExprType),
    /// An interaction leaves out a field the host requires.
    #[error("Interaction {1} must set {2}")]
    MissingInteractionField(TokenLocation, SmolStr, SmolStr),
    /// An assignment to an aspect's field outside an effect. In a `fn`, the message adds that it is
    /// a pure function, here and below.
    #[error("Only an effect may write {1}{2}")]
    WriteOutsideEffect(TokenLocation, SmolStr, String),
    /// A host command or an action named outside an effect.
    #[error("Only an effect may call {1}{2}")]
    CallOutsideEffect(TokenLocation, SmolStr, String),
    /// An assignment to a config field, which play never changes.
    #[error("{1} is config; only state fields can be written")]
    WriteToConfig(TokenLocation, SmolStr),
    /// An assignment to a component's field that the host lets scripts read but not write.
    #[error("Scripts may read {1} but not write it")]
    NotWritable(TokenLocation, SmolStr),
    /// A goal node names neither a goal type the host registers nor a task.
    #[error("Unknown goal or task: {1}")]
    UnknownGoal(TokenLocation, SmolStr),
    /// A goal node's field is not a constant of the field's type.
    #[error("{1} must be a constant of type {2}")]
    NotAConstant(TokenLocation, SmolStr, SmolStr),
    /// A node field where it means nothing: a `priority` below a root, a `weight` outside a
    /// `Random`.
    #[error("{1} is only taken {2}")]
    MisplacedNodeField(TokenLocation, SmolStr, &'static str),
    /// A task's use leaves out a parameter without a default, or a goal node a required field.
    #[error("{1} needs {2}")]
    MissingArgument(TokenLocation, SmolStr, SmolStr),
    /// A task used within its own expansion.
    #[error("Task {1} uses itself")]
    RecursiveTask(TokenLocation, SmolStr),
    /// A task's use with children, which only its declaration gives.
    #[error("Task {1} takes no children")]
    TaskWithChildren(TokenLocation, SmolStr),
    /// A field a quest or a stage, as the message names it, does not have.
    #[error("{1} has no field {2}")]
    UnknownDeclField(TokenLocation, &'static str, SmolStr),
    /// An `on` naming nothing the engine tells what holds it.
    #[error("There is no hook {1} here")]
    UnknownHook(TokenLocation, SmolStr),
    /// A stage that would give the player nothing to read.
    #[error("Stage {1} needs a hint, since its quest has no description")]
    MissingHint(TokenLocation, SmolStr),
    #[error("Unknown stage: {1}")]
    UnknownStage(TokenLocation, SmolStr),
    /// A `next` on a stage marked `#[complete]` or `#[fail]`.
    #[error("The quest ends at {1}, which leads nowhere")]
    FinalStageLeads(TokenLocation, SmolStr),
    /// A `derived` naming itself or one declared after it.
    #[error("A derived may use only those declared above it, and {1} is not")]
    DerivedOutOfOrder(TokenLocation, SmolStr),
    #[error("A quest is not an instance, so it has no self")]
    SelfInQuest(TokenLocation),
    #[error("Unknown quest: {1}")]
    UnknownQuest(TokenLocation, SmolStr),
    #[error("Quest {1} has no fact or action {2}")]
    UnknownQuestMember(TokenLocation, SmolStr, SmolStr),
    /// The index lists a quest its module does not declare.
    #[error("{2} declares no quest with #[accessor({1})]")]
    QuestNotDeclared(TokenLocation, SmolStr, String),
    /// A broken invariant in the compiler: a bug, reported rather than panicking so that it
    /// fails one script, not the game.
    #[error("Internal compiler error: {1}")]
    Internal(TokenLocation, &'static str),
}

impl CompilationError {
    pub fn location(&self) -> TokenLocation {
        use CompilationError::*;
        match self {
            ExpectExpression(loc)
            | ExpectDeclaration(loc)
            | ExpectStatement(loc)
            | ExpectSemi(loc)
            | Expected(loc, _)
            | MismatchedTypes(loc, _, _)
            | InvalidCast(loc, _, _)
            | NotCallable(loc)
            | IncorrectNumberOfArguments(loc, _, _)
            | RecursiveType(loc, _)
            | UnresolvedType(loc)
            | UnknownType(loc, _)
            | UnknownField(loc, _, _)
            | NoFields(loc, _)
            | NotIndexable(loc, _)
            | NoMembers(loc, _)
            | UnknownSymbol(loc, _)
            | TypeAsValue(loc, _)
            | InvalidBinaryOpType(loc, _, _, _)
            | InvalidUnaryOpType(loc, _, _)
            | InvalidAssignmentTarget(loc)
            | FunctionRedefinition(loc, _)
            | NameRedefinition(loc, _)
            | UnresolvedImport(loc, _, _)
            | PrivateImport(loc, _)
            | ImportCycle(loc, _)
            | InTask(loc, _, _)
            | Unsupported(loc, _)
            | UnknownAttribute(loc, _)
            | NoAccessor(loc, _, _)
            | InvalidDefault(loc, _, _)
            | UnknownInteractionField(loc, _)
            | NotALiteral(loc, _, _)
            | MissingInteractionField(loc, _, _)
            | WriteOutsideEffect(loc, _, _)
            | CallOutsideEffect(loc, _, _)
            | WriteToConfig(loc, _)
            | NotWritable(loc, _)
            | UnknownGoal(loc, _)
            | NotAConstant(loc, _, _)
            | MisplacedNodeField(loc, _, _)
            | MissingArgument(loc, _, _)
            | RecursiveTask(loc, _)
            | TaskWithChildren(loc, _)
            | UnknownDeclField(loc, _, _)
            | UnknownHook(loc, _)
            | MissingHint(loc, _)
            | UnknownStage(loc, _)
            | FinalStageLeads(loc, _)
            | DerivedOutOfOrder(loc, _)
            | SelfInQuest(loc)
            | UnknownQuest(loc, _)
            | UnknownQuestMember(loc, _, _)
            | QuestNotDeclared(loc, _, _)
            | Internal(loc, _) => *loc,
        }
    }
}

/// Loads the modules a module imports.
pub trait ModuleResolver {
    /// The module at `path` (`behaviors/work.saga`), compiled: in the asset source of
    /// `package`, or the importer's own when it is `None`. An import naming a module that is
    /// itself importing the importer is an [`CompilationError::ImportCycle`].
    fn resolve(
        &mut self,
        location: TokenLocation,
        package: Option<&str>,
        path: &str,
    ) -> impl Future<Output = Result<Arc<ScriptModule>, CompilationError>> + Send;

    /// The quest whose accessor is `name`, which a formula or a module names as `quests.name`. By
    /// default, neither may name quests.
    fn quest(
        &mut self,
        location: TokenLocation,
        _name: &str,
    ) -> impl Future<Output = Result<Arc<QuestDecl>, CompilationError>> + Send {
        async move { Err(CompilationError::Unsupported(location, QUESTS_ELSEWHERE)) }
    }
}

/// What is unsupported about a quest named where the namespace does not reach.
// TODO(X273): exemplars' formulas, and other quests.
pub(crate) const QUESTS_ELSEWHERE: &str = "quests named here";

/// A resolver for modules that import nothing: it refuses every import.
pub struct NoImports;

impl ModuleResolver for NoImports {
    async fn resolve(
        &mut self,
        location: TokenLocation,
        _package: Option<&str>,
        path: &str,
    ) -> Result<Arc<ScriptModule>, CompilationError> {
        Err(CompilationError::UnresolvedImport(
            location,
            path.into(),
            String::new(),
        ))
    }
}

/// The error, with the line and its source token underlined.
pub fn format_error(path: &str, src: &str, err: &CompilationError) -> String {
    let location = err.location();
    format_span(path, src, location.start(), location.end(), err)
}

/// `err`, located at `start..end` in `text`, the file at `path`, with the line and the span
/// underlined.
pub fn format_span(
    path: &str,
    text: &str,
    start: usize,
    end: usize,
    err: &impl std::fmt::Display,
) -> String {
    let mut offset = 0;
    for (line_index, line) in text.split('\n').enumerate() {
        let end_offset = offset + line.len();
        if offset <= start && start <= end_offset {
            let column = start - offset;
            let width = end.min(end_offset).saturating_sub(start).max(1);
            return format!(
                "{path}:{}:{} {err}\n{line}\n{}{}",
                line_index + 1,
                column + 1,
                " ".repeat(column),
                "^".repeat(width)
            );
        }
        offset = end_offset + 1;
    }
    format!("{path}:{start} {err}")
}

/// How deeply brackets and prefix operators may nest. The parser recurses on each, so without a
/// limit a deep enough script would overflow the stack, which aborts the process.
const MAX_NESTING: usize = 128;

/// Rejects source whose brackets or runs of prefix operators nest deeper than [`MAX_NESTING`],
/// before the parser recurses into them. String literals are skipped.
fn check_nesting(src: &str) -> Result<(), CompilationError> {
    let mut depth = 0usize;
    let mut prefix_run = 0usize;
    let mut chars = src.char_indices();
    while let Some((offset, c)) = chars.next() {
        let too_deep = || {
            CompilationError::Unsupported(
                TokenLocation::new(offset, offset + 1),
                "nesting this deep",
            )
        };
        match c {
            '"' => {
                // Skip to the closing quote, past escapes.
                while let Some((_, c)) = chars.next() {
                    match c {
                        '\\' => {
                            chars.next();
                        }
                        '"' => break,
                        _ => {}
                    }
                }
                prefix_run = 0;
            }
            '(' | '{' | '[' => {
                depth += 1;
                if depth > MAX_NESTING {
                    return Err(too_deep());
                }
            }
            ')' | '}' | ']' => depth = depth.saturating_sub(1),
            '!' | '-' | '~' => {
                prefix_run += 1;
                if prefix_run > MAX_NESTING {
                    return Err(too_deep());
                }
            }
            c if c.is_whitespace() => {}
            _ => prefix_run = 0,
        }
    }
    Ok(())
}

fn transform_parse_error(err: ParseError<LineCol>) -> CompilationError {
    let location = TokenLocation::new(err.location.offset, err.location.offset + 1);
    for token in err.expected.tokens() {
        match token {
            "expression" => return CompilationError::ExpectExpression(location),
            "declaration" => return CompilationError::ExpectDeclaration(location),
            "statement" => return CompilationError::ExpectStatement(location),
            "semicolon" => return CompilationError::ExpectSemi(location),
            _ => {}
        }
    }
    CompilationError::Expected(location, err.expected.to_string().into())
}

/// Compile a module: a file of declarations.
pub async fn compile_module(
    path: &str,
    src: &str,
    host: &HostState,
    resolver: &mut impl ModuleResolver,
) -> Result<ScriptModule, CompilationError> {
    let mut module = ScriptModule {
        path: path.to_string(),
        source: src.into(),
        ..Default::default()
    };
    check_nesting(src)?;
    let ast_arena = Bump::new();
    let ast = formula_parser::module(src, &ast_arena).map_err(transform_parse_error)?;
    resolve_imports(&mut module, ast, resolver).await?;
    let quests = resolve_quests(ast, resolver).await?;
    // The modules whose tasks it may expand, held while their sources are parsed again.
    let task_modules = modules_with_tasks(&module);
    let tasks = TaskScopes::new(host, &module, ast, src, &task_modules, &ast_arena)?;
    let expr_arena = Bump::new();
    let exprs = build_module_exprs(
        host,
        &mut module,
        ast,
        &ast_arena,
        ModuleNames {
            tasks: &tasks,
            quests: &quests,
        },
        &expr_arena,
    )?;
    gen_code(&mut module, &exprs, host)?;
    module.required_decls = module
        .aspects
        .iter()
        .chain(module.imported_aspects.iter())
        .cloned()
        .collect();
    Ok(module)
}

/// Compile a formula: statements and a result of type `result_type`, which run as the module's
/// [`ScriptModule::DEFAULT`] function.
/// The formula reads the scripted aspects of `scripted` through their accessors, and calls a
/// module's functions by their full names, `package::a::b::f()`, the modules found by `resolver`,
/// as are the quests whose facts it reads, `quests.name.fact`.
pub async fn compile_formula(
    path: &str,
    src: &str,
    host: &HostState,
    resolver: &mut impl ModuleResolver,
    result_type: ExprType,
    scripted: &[Arc<AspectDecl>],
) -> Result<ScriptModule, CompilationError> {
    compile_embedded(path, src, host, resolver, result_type, false, scripted).await
}

/// Compile an effect embedded in an asset, as a dialogue option's (D162): statements run as the
/// module's [`ScriptModule::DEFAULT`] function, which may call host commands, modules' actions and
/// quests' actions (`quests.name.action()`), and write the components the host lets scripts write.
/// It has no aspect, so no state of its own to write.
pub async fn compile_effect(
    path: &str,
    src: &str,
    host: &HostState,
    resolver: &mut impl ModuleResolver,
    scripted: &[Arc<AspectDecl>],
) -> Result<ScriptModule, CompilationError> {
    compile_embedded(path, src, host, resolver, ExprType::Void, true, scripted).await
}

async fn compile_embedded(
    path: &str,
    src: &str,
    host: &HostState,
    resolver: &mut impl ModuleResolver,
    result_type: ExprType,
    effect: bool,
    scripted: &[Arc<AspectDecl>],
) -> Result<ScriptModule, CompilationError> {
    let mut module = ScriptModule {
        path: path.to_string(),
        ..Default::default()
    };
    check_nesting(src)?;
    let ast_arena = Bump::new();
    let ast = formula_parser::formula(src, &ast_arena).map_err(transform_parse_error)?;
    resolve_full_names(&mut module, ast, resolver).await?;
    let quests = resolve_quests(ast, resolver).await?;
    let expr_arena = Bump::new();
    let exprs = build_formula_exprs(
        host,
        &mut module,
        ast,
        result_type,
        effect,
        FormulaNames {
            scripted,
            quests: &quests,
        },
        &expr_arena,
    )?;
    gen_code(&mut module, &exprs, host)?;
    Ok(module)
}
