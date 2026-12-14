use std::sync::Arc;

use super::{
    decl::{DeclKind, Scope},
    types::ExprType,
};
use crate::{
    compiler::CompilationError,
    syntax::ast::{ASTNode, NodeKind},
};

/// Convert AST types to type expressions.
pub(crate) fn resolve_types(scope: &Scope, ast: &ASTNode) -> Result<ExprType, CompilationError> {
    match &ast.kind {
        NodeKind::Ident(ident) => {
            let Some((_, decl)) = scope.lookup(ident) else {
                return Err(CompilationError::UnknownType(ast.location, (*ident).into()));
            };
            match &decl.kind {
                DeclKind::TypeAlias | DeclKind::NativeType { .. } => Ok(decl.typ.clone()),
                _ => Err(CompilationError::UnknownType(ast.location, (*ident).into())),
            }
        }
        NodeKind::ArrayType(element, Some(len)) => Ok(ExprType::Array(
            Arc::new(resolve_types(scope, element)?),
            *len,
        )),
        // TODO(X86): lists whose length is not fixed.
        NodeKind::ArrayType(_, None) => Err(CompilationError::Unsupported(
            ast.location,
            "arrays without a length",
        )),
        // TODO(X87): types named through an imported module, once modules declare structs.
        NodeKind::QName(_) => Err(CompilationError::Unsupported(
            ast.location,
            "qualified type names",
        )),
        _ => Err(CompilationError::Expected(ast.location, "type".into())),
    }
}
