use super::ast::{
    ASTAspectField, ASTAttribute, ASTDecl, ASTFunctionParam, ASTGoalNode, ASTInteraction,
    ASTInteractionField, ASTMember, ASTMemberKind, ASTNode, ASTRole, ASTSetting, ASTStage,
    ASTTaskParam, ASTTransition, FloatSuffix, IntegerSuffix, NodeKind,
};
use super::location::TokenLocation;
use super::oper::{BinaryOp, UnaryOp};
use crate::sema::decl::DeclVisibility;
use bumpalo::Bump;

/// What an aspect's braces hold, in the order written.
enum AspectItem<'a> {
    Field(&'a ASTAspectField<'a>),
    Interaction(&'a ASTInteraction<'a>),
    Goals(&'a [&'a ASTGoalNode<'a>]),
}

/// What a quest's braces hold, in the order written.
enum QuestItem<'a> {
    Field(&'a ASTInteractionField<'a>),
    Member(&'a ASTMember<'a>),
    Role(&'a ASTRole<'a>),
    Setting(&'a ASTSetting<'a>),
    Stages(&'a [&'a ASTStage<'a>]),
}

/// What a stage's braces hold, in the order written.
enum StageItem<'a> {
    Field(&'a ASTInteractionField<'a>),
    Hook(&'a ASTMember<'a>),
    Next(&'a ASTTransition<'a>),
}

/// The right side of `in`. An upper bound comes with the comparison it makes: `<` after `..`, `<=`
/// after `..=`.
enum RangeBounds<'a> {
    /// `low..`
    From(&'a ASTNode<'a>),
    /// `..high`
    To(BinaryOp, &'a ASTNode<'a>),
    /// `low..high`
    Between(&'a ASTNode<'a>, BinaryOp, &'a ASTNode<'a>),
}

/// `value in range` as the comparisons it stands for, which share `value`'s tree and so evaluate
/// it once for each bound.
fn in_range<'a>(
    arena: &'a Bump,
    value: &'a ASTNode<'a>,
    range: RangeBounds<'a>,
) -> &'a ASTNode<'a> {
    match range {
        RangeBounds::From(low) => binary(arena, BinaryOp::Ge, value, low),
        RangeBounds::To(op, high) => binary(arena, op, value, high),
        RangeBounds::Between(low, op, high) => {
            let low = binary(arena, BinaryOp::Ge, value, low);
            binary(arena, BinaryOp::LogAnd, low, binary(arena, op, value, high))
        }
    }
}

fn binary<'a>(
    arena: &'a Bump,
    op: BinaryOp,
    lhs: &'a ASTNode<'a>,
    rhs: &'a ASTNode<'a>,
) -> &'a ASTNode<'a> {
    let location = lhs.location.union(rhs.location);
    arena.alloc(ASTNode::new(
        location,
        NodeKind::BinaryExpr { op, lhs, rhs },
    ))
}

fn assign_op<'a>(
    arena: &'a Bump,
    op: BinaryOp,
    lhs: &'a ASTNode<'a>,
    rhs: &'a ASTNode<'a>,
) -> &'a ASTNode<'a> {
    let location = lhs.location.union(rhs.location);
    arena.alloc(ASTNode::new(location, NodeKind::AssignOp { op, lhs, rhs }))
}

fn unary<'a>(arena: &'a Bump, op: UnaryOp, start: usize, arg: &'a ASTNode<'a>) -> &'a ASTNode<'a> {
    let location = arg.location.union((start, start + 1));
    arena.alloc(ASTNode::new(location, NodeKind::UnaryExpr { op, arg }))
}

fn member<'a>(
    arena: &'a Bump,
    (start, end): (usize, usize),
    kind: ASTMemberKind,
    name: &'a str,
    body: &'a ASTNode<'a>,
) -> &'a ASTMember<'a> {
    arena.alloc(ASTMember {
        location: TokenLocation::new(start, end),
        kind,
        name,
        body,
    })
}

peg::parser! {
    pub(crate) grammar formula_parser<'a>(arena: &'a Bump) for str {
        rule ws() = quiet!{[' ' | '\n' | '\r' | '\t']}
        rule line_comment() = quiet!{("//" [^'\n']*)}
        rule _() = quiet!{(ws() / line_comment())*}

        rule digits() = n:$(['0'..='9']['0'..='9' | '_']*) { }
        rule name() -> &'a str =
            n:$(['a'..='z' | 'A'..='Z' | '_']['a'..='z' | 'A'..='Z' | '0'..='9' | '_']*)
            {
                arena.alloc_str(n)
            }

        rule lit_float() -> &'a ASTNode<'a> =
            start:position!()
            n:$(
                // Two dots are a range's: `0..10`.
                digits() &("." !"." / ['e' | 'f'])
                ("." !"." ['0'..='9' | '_']*)?
                ("e" ['+' | '-']? digits())?
            )
            s:("f32" { FloatSuffix::F32 } / "f64" { FloatSuffix::F64 })?
            end:position!()
        {?
            let value = n.replace('_', "").parse::<f64>().map_err(|_| "valid float literal")?;
            Ok(arena.alloc(ASTNode::new(
                (start, end),
                NodeKind::LitFloat(value, s.unwrap_or(FloatSuffix::F32)),
            )))
        }

        rule lit_int() -> &'a ASTNode<'a> =
            start:position!()
            n:$digits()
            s:("i32" { IntegerSuffix::I32 } / "i64" { IntegerSuffix::I64 })?
            end:position!()
        {?
            let value = n.replace('_', "").parse::<i64>().map_err(|_| "valid integer literal")?;
            Ok(arena.alloc(ASTNode::new(
                (start, end),
                NodeKind::LitInt(value, s.unwrap_or(IntegerSuffix::Unsized)),
            )))
        }

        rule index() -> usize = n:$digits()
        {?
            n.replace('_', "").parse::<usize>().map_err(|_| "valid tuple index")
        }

        rule unicode_escape() -> char =
            ['u'] ['{'] d:$(['0'..='9' | 'a'..='f' | 'A'..='F']*<1,6>) ['}']
        {?
            u32::from_str_radix(d, 16)
                .ok()
                .and_then(core::char::from_u32)
                .ok_or("valid unicode escape")
        }

        rule lit_string() -> &'a ASTNode<'a> =
            start:position!()
            ['"']
            s:(
                // As in Rust, a backslash at a line's end continues the string at the next line's
                // first character.
                "\\" "\r"? "\n" ws()* { None }
                / (['\\'] ch:(
                    ['n'] { '\n' }
                    / ['r'] { '\r' }
                    / ['t'] { '\t' }
                    / ['"'] { '\"' }
                    / ['\''] { '\'' }
                    / ['\\'] { '\\' }
                    / ['0'] { '\0' }
                    / unicode_escape()
                ) { Some(ch) })
                / ch:[^'"' | '\\'] { Some(ch) }
                / expected!("string char")
            )*
            ['"']
            end:position!()
        {
            let value: String = s.into_iter().flatten().collect();
            arena.alloc(ASTNode::new((start, end), NodeKind::LitString(arena.alloc_str(&value))))
        }

        rule lit_bool() -> &'a ASTNode<'a> =
            start:position!()
            value:( "true" { true } / "false" { false } ) kw_end()
            end:position!()
        {
            arena.alloc(ASTNode::new((start, end), NodeKind::LitBool(value)))
        }

        rule ident() -> &'a ASTNode<'a> =
            start:position!()
            n:name()
            end:position!()
        {
            arena.alloc(ASTNode::new((start, end), NodeKind::Ident(n)))
        }

        /// An operand. An `if` or a block is an expression anywhere, as in Rust.
        rule primary() -> &'a ASTNode<'a> = if_stmt() / block() / atom()

        /// An operand but for a bare `if` or block.
        rule atom() -> &'a ASTNode<'a> =
        e:(
            lit_float()
            / lit_int()
            / lit_string()
            / lit_bool()
            / qname()
            / array_lit()
            / "(" _ e:expr() _ ")" { e }
            / expected!("expression")
        ) { e }

        rule binop() -> &'a ASTNode<'a> = precedence!{
            lhs:(@) _ "=" _ rhs:@ {
                let location = lhs.location.union(rhs.location);
                arena.alloc(ASTNode::new(location, NodeKind::Assign { lhs, rhs }))
            }
            lhs:(@) _ "+=" _ rhs:@ { assign_op(arena, BinaryOp::Add, lhs, rhs) }
            lhs:(@) _ "-=" _ rhs:@ { assign_op(arena, BinaryOp::Sub, lhs, rhs) }
            lhs:(@) _ "*=" _ rhs:@ { assign_op(arena, BinaryOp::Mul, lhs, rhs) }
            lhs:(@) _ "/=" _ rhs:@ { assign_op(arena, BinaryOp::Div, lhs, rhs) }
            lhs:(@) _ "%=" _ rhs:@ { assign_op(arena, BinaryOp::Mod, lhs, rhs) }
            lhs:(@) _ "|=" _ rhs:@ { assign_op(arena, BinaryOp::BitOr, lhs, rhs) }
            lhs:(@) _ "&=" _ rhs:@ { assign_op(arena, BinaryOp::BitAnd, lhs, rhs) }
            lhs:(@) _ "^=" _ rhs:@ { assign_op(arena, BinaryOp::BitXor, lhs, rhs) }
            lhs:(@) _ "<<=" _ rhs:@ { assign_op(arena, BinaryOp::Shl, lhs, rhs) }
            lhs:(@) _ ">>=" _ rhs:@ { assign_op(arena, BinaryOp::Shr, lhs, rhs) }
            --
            lhs:(@) _ "||" _ rhs:@ { binary(arena, BinaryOp::LogOr, lhs, rhs) }
            --
            lhs:(@) _ "&&" _ rhs:@ { binary(arena, BinaryOp::LogAnd, lhs, rhs) }
            --
            lhs:(@) _ "==" _ rhs:@ { binary(arena, BinaryOp::Eq, lhs, rhs) }
            lhs:(@) _ "!=" _ rhs:@ { binary(arena, BinaryOp::Ne, lhs, rhs) }
            lhs:(@) _ ">=" _ rhs:@ { binary(arena, BinaryOp::Ge, lhs, rhs) }
            lhs:(@) _ "<=" _ rhs:@ { binary(arena, BinaryOp::Le, lhs, rhs) }
            lhs:(@) _ ">" !['>' | '='] _ rhs:@ { binary(arena, BinaryOp::Gt, lhs, rhs) }
            lhs:(@) _ "<" !['<' | '='] _ rhs:@ { binary(arena, BinaryOp::Lt, lhs, rhs) }
            value:(@) _ "in" kw_end() _ range:range() { in_range(arena, value, range) }
            --
            lhs:(@) _ "|" !['|' | '='] _ rhs:@ { binary(arena, BinaryOp::BitOr, lhs, rhs) }
            --
            lhs:(@) _ "^" !['='] _ rhs:@ { binary(arena, BinaryOp::BitXor, lhs, rhs) }
            --
            lhs:(@) _ "&" !['&' | '='] _ rhs:@ { binary(arena, BinaryOp::BitAnd, lhs, rhs) }
            --
            lhs:(@) _ "<<" !['='] _ rhs:@ { binary(arena, BinaryOp::Shl, lhs, rhs) }
            lhs:(@) _ ">>" !['='] _ rhs:@ { binary(arena, BinaryOp::Shr, lhs, rhs) }
            --
            lhs:(@) _ "+" !['='] _ rhs:@ { binary(arena, BinaryOp::Add, lhs, rhs) }
            lhs:(@) _ "-" !['='] _ rhs:@ { binary(arena, BinaryOp::Sub, lhs, rhs) }
            --
            lhs:(@) _ "*" !['='] _ rhs:@ { binary(arena, BinaryOp::Mul, lhs, rhs) }
            lhs:(@) _ "/" !['='] _ rhs:@ { binary(arena, BinaryOp::Div, lhs, rhs) }
            lhs:(@) _ "%" !['='] _ rhs:@ { binary(arena, BinaryOp::Mod, lhs, rhs) }
            --
            arg:(@) _ "as" _ typ:@ {
                let location = arg.location.union(typ.location);
                arena.alloc(ASTNode::new(location, NodeKind::Cast { arg, typ }))
            }
            --
            start:position!() "-" arg:(@) { unary(arena, UnaryOp::Neg, start, arg) }
            start:position!() "!" arg:(@) { unary(arena, UnaryOp::Not, start, arg) }
            start:position!() "~" arg:(@) { unary(arena, UnaryOp::BitNot, start, arg) }
            func:(@) _ start:position!() "(" _ args:(a: expr() ** (_ "," _) { a }) _ ")" end:position!() {
                let location = func.location.union((start, end));
                arena.alloc(
                    ASTNode::new(location, NodeKind::Call(func, arena.alloc_slice_copy(args.as_slice()))))
            }
            base:(@) _ "." _ start:position!() field:name() end:position!() {
                let location = base.location.union((start, end));
                arena.alloc(ASTNode::new(location, NodeKind::FieldName(base, field)))
            }
            base:(@) _ "." _ start:position!() index:index() end:position!() {
                let location = base.location.union((start, end));
                arena.alloc(ASTNode::new(location, NodeKind::FieldIndex(base, index)))
            }
            base:(@) _ start:position!() "[" _ index:expr() _ "]" end:position!() {
                let location = base.location.union((start, end));
                arena.alloc(ASTNode::new(location, NodeKind::Index(base, index)))
            }
            p:primary() { p }
        }

        /// A name, a literal, a negated one, or anything in parentheses. Not a bare block, which in
        /// `if x in 3.. { }` is the `if`'s.
        rule range_bound() -> &'a ASTNode<'a> =
            start:position!() "-" _ arg:atom() { unary(arena, UnaryOp::Neg, start, arg) }
            / atom()

        rule range_end() -> (BinaryOp, &'a ASTNode<'a>) =
            op:("..=" { BinaryOp::Le } / ".." { BinaryOp::Lt }) _ high:range_bound() { (op, high) }

        rule range() -> RangeBounds<'a> =
            low:range_bound() _ end:range_end() { RangeBounds::Between(low, end.0, end.1) }
            / low:range_bound() _ ".." !"=" { RangeBounds::From(low) }
            / end:range_end() { RangeBounds::To(end.0, end.1) }

        pub rule expr() -> &'a ASTNode<'a> = l:binop() { l } / expected!("expression")

        rule empty_stmt() -> &'a ASTNode<'a> = start:position!() ";" {
            arena.alloc(ASTNode::new((start, start + 1), NodeKind::Empty))
        }

        rule qname() -> &'a ASTNode<'a> =
            start:position!()
            n:(ident() ++ (_ "::" _))
            end:position!()
            {
                if n.len() == 1 {
                    n[0]
                } else {
                    let names = arena.alloc_slice_copy(n.as_slice());
                    arena.alloc(ASTNode::new((start, end), NodeKind::QName(names)))
                }
            }

        rule type_name() -> &'a ASTNode<'a> = n:qname() { n }

        rule array_type() -> &'a ASTNode<'a> =
            start:position!()
            "[" _ element:type_expr() _ len:(";" _ n:index() _ { n })? "]"
            end:position!()
        {
            arena.alloc(ASTNode::new((start, end), NodeKind::ArrayType(element, len)))
        }

        rule array_lit() -> &'a ASTNode<'a> =
            start:position!()
            "[" _ elements:(e:expr() ++ (_ "," _) { e }) _ "]"
            end:position!()
        {
            let elements = arena.alloc_slice_copy(elements.as_slice());
            arena.alloc(ASTNode::new((start, end), NodeKind::ArrayLit(elements)))
        }

        pub rule type_expr() -> &'a ASTNode<'a> = type_name() / array_type()

        pub rule var_decl() -> &'a ASTNode<'a> =
            start:position!()
            is_const:("let" { false } / "const" { true }) kw_end()
            _ id:name()
            ty:(_ ":" _ ty:type_expr() { ty })?
            init: (_ "=" _ e:expr() { e })?
            _ ";"
            end:position!() {
                let location = (start, end);
                arena.alloc(ASTNode::new(location, NodeKind::Decl(arena.alloc(ASTDecl::Let {
                    name: id,
                    visibility: DeclVisibility::Private,
                    typ: ty,
                    value: init,
                    is_const
                }))))
            }

        pub rule condition() -> &'a ASTNode<'a> = e:expr() { e } / expected!("condition")

        // Cached, as `block` is: one that ends a block is tried as a statement, an expression and
        // the block's result, so without it nested ones would take time exponential in their depth.
        #[cache]
        pub(crate) rule if_stmt() -> &'a ASTNode<'a> =
            start:position!()
            "if" kw_end()
            _ condition:condition()
            _ then_block:block()
            else_block: (
                _ "else"
                _ s:(
                    s:block() { s }
                    / s:if_stmt() { s }
                ) { s }
            )?
            end:position!()
            {
                let location = (start, end);
                // Shared, since the cache clones it.
                &*arena.alloc(ASTNode::new(location, NodeKind::If {
                    condition, then_block, else_block
                }))
            }

        rule stmt() -> &'a ASTNode<'a> =
            _
            s:(
                s0:empty_stmt() { s0 }
                / v:var_decl() { v }
                / i:if_stmt() !contents_end() { i }
                / b:block() !contents_end() { b }
                / s:expr() (";" / expected!("semicolon")) { s }
            )
            { s } / expected!("statement")

        /// The end of a block or formula: an `if` or block just before it is its result.
        rule contents_end() = _ ("}" / ![_])

        rule block_contents() -> (Vec<&'a ASTNode<'a>>, Option<&'a ASTNode<'a>>)  =
            l:(stmt()*)
            f:(
                _ e: if_stmt() { e }
                / _ e: block() { e }
                / _ e: expr() { e }
            )?
            _
        {
            (l, f)
        }

        #[cache]
        pub(crate) rule block() -> &'a ASTNode<'a> =
            start:position!()
            "{"
            c:block_contents()
            "}"
            end:position!()
        {
            let location = (start, end);
            let stmts = arena.alloc_slice_copy(c.0.as_slice());
            &*arena.alloc(ASTNode::new(location, NodeKind::Block(stmts, c.1)))
        }

        rule visibility() -> DeclVisibility =
            "pub" { DeclVisibility::Public } / { DeclVisibility::Private }

        rule param_decl() -> &'a ASTFunctionParam<'a> =
            start:position!()
            id:name() _ ":" _ ty:type_expr()
            end:position!()
        {
            arena.alloc(ASTFunctionParam {
                location: TokenLocation::new(start, end),
                name: id,
                typ: ty,
            })
        }

        pub rule param_list() -> &'a[&'a ASTFunctionParam<'a>] =
            "(" _ params:(param_decl() ** (_ "," _)) _ ("," _)? ")"
            { arena.alloc_slice_copy(params.as_slice()) }

        rule func_return() -> &'a ASTNode<'a> = "->" _ t:type_expr() { t }
        rule func_defn() -> &'a ASTNode<'a> =
            start:position!()
            vis:visibility() _
            "fn" _ id:name() _ p:param_list() _ ret:func_return()? _
            body:block()
            end:position!()
        {
            let location = (start, end);
            arena.alloc(ASTNode::new(location, NodeKind::Decl(arena.alloc(ASTDecl::Function {
                name: id,
                visibility: vis,
                is_action: false,
                params: p,
                ret,
                body,
            }))))
        }

        /// `action name(param: Type) { ... }`, which returns nothing.
        rule action_defn() -> &'a ASTNode<'a> =
            start:position!()
            vis:visibility() _
            "action" kw_end() _ id:name() _ p:param_list() _
            body:block()
            end:position!()
        {
            let decl = arena.alloc(ASTDecl::Function {
                name: id,
                visibility: vis,
                is_action: true,
                params: p,
                ret: None,
                body,
            });
            arena.alloc(ASTNode::new((start, end), NodeKind::Decl(decl)))
        }

        rule struct_field() = name() _ ":" _ type_expr()

        rule struct_defn() -> &'a ASTNode<'a> =
            start:position!()
            visibility() _
            "struct" _ name() _
            "{" _ (struct_field() ** (_ "," _)) _ ("," _)? "}"
            end:position!()
        {
            let decl = arena.alloc(ASTDecl::Struct);
            arena.alloc(ASTNode::new((start, end), NodeKind::Decl(decl)))
        }

        /// The end of a keyword: no character that would continue a name.
        rule kw_end() = !['a'..='z' | 'A'..='Z' | '0'..='9' | '_']

        rule attribute() -> &'a ASTAttribute<'a> =
            start:position!()
            "#[" _ n:name() _
            args:("(" _ a:(e:expr() ** (_ "," _)) _ ("," _)? ")" { a })? _
            "]"
            end:position!()
        {
            arena.alloc(ASTAttribute {
                location: TokenLocation::new(start, end),
                name: n,
                args: arena.alloc_slice_copy(args.unwrap_or_default().as_slice()),
            })
        }

        rule aspect_field() -> &'a ASTAspectField<'a> =
            start:position!()
            attrs:(a:attribute() _ { a })*
            is_state:("state" kw_end() _ !":" { true })?
            n:name() _ ":" _ ty:type_expr()
            default:(_ "=" _ e:expr() { e })?
            end:position!()
        {
            arena.alloc(ASTAspectField {
                location: TokenLocation::new(start, end),
                attrs: arena.alloc_slice_copy(attrs.as_slice()),
                name: n,
                is_state: is_state.is_some(),
                typ: ty,
                default,
            })
        }

        /// `name: value`, the value an expression or a block.
        rule interaction_field() -> &'a ASTInteractionField<'a> =
            start:position!()
            n:name() _ ":" _
            value:(b:block() { b } / e:expr() { e })
            end:position!()
        {
            arena.alloc(ASTInteractionField {
                location: TokenLocation::new(start, end),
                name: n,
                value,
            })
        }

        rule interaction_defn() -> &'a ASTInteraction<'a> =
            start:position!()
            "interaction" kw_end() _ n:name() _
            "{" _ fields:(interaction_field() ** (_ "," _)) _ ("," _)? "}"
            end:position!()
        {
            arena.alloc(ASTInteraction {
                location: TokenLocation::new(start, end),
                name: n,
                fields: arena.alloc_slice_copy(fields.as_slice()),
            })
        }

        /// A goal node's field: `name: value`, the value an expression, or `name` alone, as Rust's
        /// shorthand, for `name: name`.
        rule goal_field() -> &'a ASTInteractionField<'a> =
            start:position!()
            n:name() _ ":" _ value:expr()
            end:position!()
        {
            arena.alloc(ASTInteractionField {
                location: TokenLocation::new(start, end),
                name: n,
                value,
            })
        }
            / start:position!() n:name() end:position!() &(_ ("," / "}"))
        {
            let value = arena.alloc(ASTNode::new((start, end), NodeKind::Ident(n)));
            arena.alloc(ASTInteractionField {
                location: TokenLocation::new(start, end),
                name: n,
                value,
            })
        }

        /// `Type { field: value, ... } [ child, ... ]`, the braces and brackets optional, the type
        /// named through an imported module as `module::Type`.
        pub(crate) rule goal_node() -> &'a ASTGoalNode<'a> =
            start:position!()
            namespace:(s:name() _ "::" _ { s })?
            n:name()
            fields:(_ "{" _ f:(goal_field() ** (_ "," _)) _ ("," _)? "}" { f })?
            children:(_ "[" _ c:goal_nodes() "]" { c })?
            end:position!()
        {
            arena.alloc(ASTGoalNode {
                location: TokenLocation::new(start, end),
                namespace,
                type_name: n,
                fields: arena.alloc_slice_copy(fields.unwrap_or_default().as_slice()),
                children: children.unwrap_or_default(),
            })
        }

        /// Nodes separated by commas, a trailing one allowed.
        rule goal_nodes() -> &'a [&'a ASTGoalNode<'a>] =
            nodes:(goal_node() ** (_ "," _)) _ ("," _)?
        {
            arena.alloc_slice_copy(nodes.as_slice())
        }

        rule goals_block() -> &'a [&'a ASTGoalNode<'a>] =
            "goals" kw_end() _ "{" _ nodes:goal_nodes() "}" { nodes }

        /// A field, which a comma ends unless it is last, or an interaction or a goals block,
        /// which may take one.
        rule aspect_item() -> AspectItem<'a> =
            i:interaction_defn() _ ("," _)? { AspectItem::Interaction(i) }
            / g:goals_block() _ ("," _)? { AspectItem::Goals(g) }
            / f:aspect_field() _ ("," _ / &"}") { AspectItem::Field(f) }

        rule aspect_defn() -> &'a ASTNode<'a> =
            start:position!()
            attrs:(a:attribute() _ { a })*
            "aspect" kw_end() _ n:name() _
            "for" kw_end() _ kinds:(name() ++ (_ "," _)) _
            "{" _ items:(aspect_item()*) "}"
            end:position!()
        {?
            let mut fields = Vec::new();
            let mut interactions = Vec::new();
            let mut goals = None;
            for item in items {
                match item {
                    AspectItem::Field(f) => fields.push(f),
                    AspectItem::Interaction(i) => interactions.push(i),
                    AspectItem::Goals(g) if goals.is_none() => goals = Some(g),
                    AspectItem::Goals(..) => return Err("one goals block"),
                }
            }
            let decl = arena.alloc(ASTDecl::Aspect {
                attrs: arena.alloc_slice_copy(attrs.as_slice()),
                name: n,
                kinds: arena.alloc_slice_copy(kinds.as_slice()),
                fields: arena.alloc_slice_copy(fields.as_slice()),
                interactions: arena.alloc_slice_copy(interactions.as_slice()),
                goals,
            });
            Ok(arena.alloc(ASTNode::new((start, end), NodeKind::Decl(decl))))
        }

        rule task_param() -> &'a ASTTaskParam<'a> =
            start:position!()
            n:name() _ ":" _ ty:type_expr()
            default:(_ "=" _ e:expr() { e })?
            end:position!()
        {
            arena.alloc(ASTTaskParam {
                location: TokenLocation::new(start, end),
                name: n,
                typ: ty,
                default,
            })
        }

        rule task_defn() -> &'a ASTNode<'a> =
            start:position!()
            vis:visibility() _
            "task" kw_end() _ n:name() _
            params:("(" _ p:(task_param() ** (_ "," _)) _ ("," _)? ")" _ { p })?
            "{" _ root:goal_node() _ ("," _)? "}"
            end:position!()
        {
            let decl = arena.alloc(ASTDecl::Task {
                name: n,
                visibility: vis,
                params: arena.alloc_slice_copy(params.unwrap_or_default().as_slice()),
                root,
            });
            arena.alloc(ASTNode::new((start, end), NodeKind::Decl(decl)))
        }

        rule derived_member() -> &'a ASTMember<'a> =
            start:position!()
            "derived" kw_end() _ n:name() _ "=" _ body:expr() _ ";"
            end:position!()
        { member(arena, (start, end), ASTMemberKind::Derived, n, body) }

        rule action_member() -> &'a ASTMember<'a> =
            start:position!() "action" kw_end() _ n:name() _ body:block() end:position!()
        { member(arena, (start, end), ASTMemberKind::Action, n, body) }

        rule hook_member() -> &'a ASTMember<'a> =
            start:position!() "on" kw_end() _ n:name() _ body:block() end:position!()
        { member(arena, (start, end), ASTMemberKind::Hook, n, body) }

        rule transition() -> &'a ASTTransition<'a> =
            start:position!()
            "next" _ ":" _ target:name() _ "when" kw_end() _ when:expr()
            end:position!()
        {
            arena.alloc(ASTTransition {
                location: TokenLocation::new(start, end),
                target,
                when,
            })
        }

        /// The end of an item that a comma ends unless it is last.
        rule item_end() = _ ("," _ / &"}")

        rule stage_item() -> StageItem<'a> =
            t:transition() item_end() { StageItem::Next(t) }
            / h:hook_member() _ ("," _)? { StageItem::Hook(h) }
            / !("next" kw_end()) f:interaction_field() item_end() { StageItem::Field(f) }

        rule stage_defn() -> &'a ASTStage<'a> =
            start:position!()
            attrs:(a:attribute() _ { a })*
            n:name() _ "{" _ items:(stage_item()*) "}"
            end:position!()
        {
            let mut fields = Vec::new();
            let mut hooks = Vec::new();
            let mut next = Vec::new();
            for item in items {
                match item {
                    StageItem::Field(field) => fields.push(field),
                    StageItem::Hook(hook) => hooks.push(hook),
                    StageItem::Next(transition) => next.push(transition),
                }
            }
            arena.alloc(ASTStage {
                location: TokenLocation::new(start, end),
                attrs: arena.alloc_slice_copy(attrs.as_slice()),
                name: n,
                fields: arena.alloc_slice_copy(fields.as_slice()),
                hooks: arena.alloc_slice_copy(hooks.as_slice()),
                next: arena.alloc_slice_copy(next.as_slice()),
            })
        }

        rule stages_block() -> &'a [&'a ASTStage<'a>] =
            "stages" kw_end() _ "{" _ stages:(s:stage_defn() _ ("," _)? { s })* "}"
        { arena.alloc_slice_copy(stages.as_slice()) }

        rule role_defn() -> &'a ASTRole<'a> =
            start:position!()
            "role" kw_end() _ n:name() _ "=" _ kind:name() _ "(" _ label:expr() _ ")" _
            "{" _ fields:(interaction_field() ** (_ "," _)) _ ("," _)? "}"
            end:position!()
        {
            arena.alloc(ASTRole {
                location: TokenLocation::new(start, end),
                name: n,
                kind,
                label,
                fields: arena.alloc_slice_copy(fields.as_slice()),
            })
        }

        rule setting_defn() -> &'a ASTSetting<'a> =
            start:position!()
            "setting" kw_end() _ n:name() _ "=" _ kind:name() _ "(" _ place:expr() _ ")" _ ";"
            end:position!()
        {
            arena.alloc(ASTSetting {
                location: TokenLocation::new(start, end),
                name: n,
                kind,
                place,
            })
        }

        rule quest_item() -> QuestItem<'a> =
            m:(derived_member() / action_member() / hook_member()) _ ("," _)?
            { QuestItem::Member(m) }
            / r:role_defn() _ ("," _)? { QuestItem::Role(r) }
            / s:setting_defn() _ ("," _)? { QuestItem::Setting(s) }
            / s:stages_block() _ ("," _)? { QuestItem::Stages(s) }
            / f:interaction_field() item_end() { QuestItem::Field(f) }

        rule quest_defn() -> &'a ASTNode<'a> =
            start:position!()
            attrs:(a:attribute() _ { a })*
            "quest" kw_end() _ n:name() _
            "{" _ items:(quest_item()*) "}"
            end:position!()
        {?
            let mut fields = Vec::new();
            let mut members = Vec::new();
            let mut roles = Vec::new();
            let mut settings = Vec::new();
            let mut stages = None;
            for item in items {
                match item {
                    QuestItem::Field(field) => fields.push(field),
                    QuestItem::Member(member) => members.push(member),
                    QuestItem::Role(role) => roles.push(role),
                    QuestItem::Setting(setting) => settings.push(setting),
                    QuestItem::Stages(s) if stages.is_none() => stages = Some(s),
                    QuestItem::Stages(_) => return Err("one stages block"),
                }
            }
            let decl = arena.alloc(ASTDecl::Quest {
                attrs: arena.alloc_slice_copy(attrs.as_slice()),
                name: n,
                fields: arena.alloc_slice_copy(fields.as_slice()),
                members: arena.alloc_slice_copy(members.as_slice()),
                roles: arena.alloc_slice_copy(roles.as_slice()),
                settings: arena.alloc_slice_copy(settings.as_slice()),
                stages: stages.unwrap_or_default(),
            });
            Ok(arena.alloc(ASTNode::new((start, end), NodeKind::Decl(decl))))
        }

        rule import_items() -> Vec<&'a str> = "{" _ n:(name() ** (_ "," _)) _ ("," _)? "}" { n }

        rule import_decl() -> &'a ASTNode<'a> =
            start:position!()
            "import" _ path:(name() ++ (_ "::" _))
            items:(_ "::" _ i:import_items() { i })?
            _ ";"
            end:position!()
        {
            let path = arena.alloc_slice_copy(path.as_slice());
            let items = arena.alloc_slice_copy(items.unwrap_or_default().as_slice());
            arena.alloc(ASTNode::new((start, end), NodeKind::Import(path, items)))
        }

        pub rule decl() -> &'a ASTNode<'a>
            = i:import_decl() { i }
            / f:func_defn() { f }
            / a:action_defn() { a }
            / s:struct_defn() { s }
            / a:aspect_defn() { a }
            / t:task_defn() { t }
            / q:quest_defn() { q }
            / v:var_decl() { v }
            / expected!("declaration")

        pub rule formula() -> &'a ASTNode<'a> =
            start:position!()
            c:block_contents()
            end:position!()
        {
            let location = (start, end);
            let stmts = arena.alloc_slice_copy(c.0.as_slice());
            arena.alloc(ASTNode::new(location, NodeKind::Block(stmts, c.1)))
        }

        pub rule module() -> &'a ASTNode<'a> =
            start:position!() _ d:(d:decl() _ { d })* end:position!()
        {
            let decls = arena.alloc_slice_copy(d.as_slice());
            arena.alloc(ASTNode::new((start, end), NodeKind::Module(decls)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bumpalo::Bump;

    #[test]
    pub fn literal_int() {
        let arena = Bump::new();
        let ast = formula_parser::expr("1", &arena);
        assert!(matches!(
            ast,
            Ok(ASTNode {
                kind: NodeKind::LitInt(1, IntegerSuffix::Unsized),
                ..
            })
        ));
    }

    #[test]
    pub fn literal_int_i32() {
        let arena = Bump::new();
        let ast = formula_parser::expr("1i32", &arena);
        assert!(matches!(
            ast,
            Ok(ASTNode {
                kind: NodeKind::LitInt(1, IntegerSuffix::I32),
                ..
            })
        ));
    }

    #[test]
    pub fn literal_int_i64() {
        let arena = Bump::new();
        let ast = formula_parser::expr("1_000i64", &arena);
        assert!(matches!(
            ast,
            Ok(ASTNode {
                kind: NodeKind::LitInt(1000, IntegerSuffix::I64),
                ..
            })
        ));
    }

    #[test]
    pub fn literal_float() {
        let arena = Bump::new();
        let cases = [
            ("1.0", 1.0, FloatSuffix::F32),
            ("1.", 1.0, FloatSuffix::F32),
            ("1.0e10", 1.0e10, FloatSuffix::F32),
            ("1.0f32", 1.0, FloatSuffix::F32),
            ("1.0f64", 1.0, FloatSuffix::F64),
        ];
        for (src, value, suffix) in cases {
            let ast = formula_parser::expr(src, &arena).unwrap();
            let NodeKind::LitFloat(v, s) = ast.kind else {
                panic!("{src} is not a float literal");
            };
            assert_eq!(v, value, "{src}");
            assert_eq!(s, suffix, "{src}");
        }
    }

    #[test]
    pub fn literal_string() {
        let arena = Bump::new();
        let cases = [
            ("\"hello\"", "hello"),
            ("\"hello\\n\"", "hello\n"),
            ("\"hello\\\"\"", "hello\""),
            ("\"hello\u{25ff}\"", "hello◿"),
            ("\"\\u{25ff}\"", "◿"),
        ];
        for (src, value) in cases {
            let ast = formula_parser::expr(src, &arena).unwrap();
            let NodeKind::LitString(s) = ast.kind else {
                panic!("{src} is not a string literal");
            };
            assert_eq!(s, value);
        }
    }

    #[test]
    pub fn a_name_may_begin_with_a_keyword() {
        let arena = Bump::new();
        for src in ["letter = 5;", "constant = 5;"] {
            let ast = formula_parser::formula(src, &arena).unwrap();
            let NodeKind::Block([stmt], None) = ast.kind else {
                panic!("{src} is not one statement");
            };
            assert!(matches!(stmt.kind, NodeKind::Assign { .. }), "{src}");
        }
        for src in ["trueish", "falsehood"] {
            let ast = formula_parser::expr(src, &arena).unwrap();
            assert!(matches!(ast.kind, NodeKind::Ident(name) if name == src));
        }
    }

    #[test]
    pub fn invalid_unicode_escape() {
        let arena = Bump::new();
        assert!(formula_parser::expr("\"\\u{d800}\"", &arena).is_err());
        assert!(formula_parser::expr("\"\\u{ffffff}\"", &arena).is_err());
    }

    #[test]
    pub fn binop_add() {
        let arena = Bump::new();
        let ast = formula_parser::expr("1.0 + 5", &arena);
        match ast {
            Ok(ASTNode {
                kind: NodeKind::BinaryExpr { op, lhs, rhs },
                location,
                ..
            }) => {
                assert_eq!(location.start(), 0);
                assert_eq!(location.end(), 7);
                assert_eq!(*op, BinaryOp::Add);
                assert!(matches!(
                    lhs.kind,
                    NodeKind::LitFloat(1.0, FloatSuffix::F32)
                ));
                assert!(matches!(
                    rhs.kind,
                    NodeKind::LitInt(5, IntegerSuffix::Unsized)
                ));
            }
            _ => panic!(),
        }
    }

    #[test]
    pub fn binop_shift_and_compare() {
        let arena = Bump::new();
        let ast = formula_parser::expr("1 << 2 < 8", &arena).unwrap();
        let NodeKind::BinaryExpr { op, lhs, .. } = ast.kind else {
            panic!()
        };
        assert_eq!(op, BinaryOp::Lt);
        assert!(matches!(
            lhs.kind,
            NodeKind::BinaryExpr {
                op: BinaryOp::Shl,
                ..
            }
        ));
    }

    #[test]
    pub fn unary_location() {
        let arena = Bump::new();
        let ast = formula_parser::expr("!x", &arena).unwrap();
        assert_eq!(ast.location.start(), 0);
        assert_eq!(ast.location.end(), 2);
    }

    #[test]
    pub fn binop_err() {
        let arena = Bump::new();
        let ast = formula_parser::expr("1.0 + +", &arena).unwrap_err();
        assert_eq!(ast.location.offset, 6);
    }

    #[test]
    pub fn param_list() {
        let arena = Bump::new();
        let ast = formula_parser::param_list("()", &arena).unwrap();
        assert_eq!(ast.len(), 0);

        let ast = formula_parser::param_list("(a: bool)", &arena).unwrap();
        assert_eq!(ast.len(), 1);

        let ast = formula_parser::param_list("(a: bool,)", &arena).unwrap();
        assert_eq!(ast.len(), 1);

        let ast = formula_parser::param_list("(a: bool, b: bool)", &arena).unwrap();
        assert_eq!(ast.len(), 2);

        let ast = formula_parser::param_list("(a: bool, b: bool,)", &arena).unwrap();
        assert_eq!(ast.len(), 2);
    }

    #[test]
    pub fn block() {
        let arena = Bump::new();
        let cases = [
            ("{}", 0, false),
            ("{ 10 }", 0, true),
            ("{ 10; }", 1, false),
            ("{ 10; 10 }", 1, true),
            ("{ if true { 0 } }", 0, true),
            ("{ if true { 0 } 10 }", 1, true),
            ("{ { 0 } }", 0, true),
            ("{ { 1 } { 0 } }", 1, true),
        ];
        for (src, num_stmts, has_result) in cases {
            let ast = formula_parser::block(src, &arena).unwrap();
            let NodeKind::Block(stmts, result) = ast.kind else {
                panic!("{src} is not a block")
            };
            assert_eq!(stmts.len(), num_stmts, "{src}");
            assert_eq!(result.is_some(), has_result, "{src}");
        }

        let ast = formula_parser::formula("{ 0 }", &arena).unwrap();
        let NodeKind::Block(stmts, result) = ast.kind else {
            panic!()
        };
        assert_eq!(stmts.len(), 0);
        assert!(result.is_some());
    }

    #[test]
    pub fn if_stmt() {
        let arena = Bump::new();
        let ast = formula_parser::if_stmt("if x > 0 { 1.0 }", &arena);
        match ast {
            Ok(ASTNode {
                kind:
                    NodeKind::If {
                        condition: test,
                        then_block,
                        else_block,
                    },
                location,
                ..
            }) => {
                assert_eq!(location.start(), 0);
                assert_eq!(location.end(), 16);
                assert!(matches!(test.kind, NodeKind::BinaryExpr { .. }));
                assert!(matches!(then_block.kind, NodeKind::Block(_, _)));
                assert!(else_block.is_none());
            }
            Err(err) => panic!("Parse error: {err} at {}", err.location),
            _ => panic!("Unexpected AST: {ast:?}"),
        }
    }

    #[test]
    pub fn if_else_stmt() {
        let arena = Bump::new();
        let ast = formula_parser::if_stmt("if x > 0 { 1.0 } else { 2.0 }", &arena);
        match ast {
            Ok(ASTNode {
                kind:
                    NodeKind::If {
                        condition: test,
                        then_block,
                        else_block,
                    },
                location,
                ..
            }) => {
                assert_eq!(location.start(), 0);
                assert_eq!(location.end(), 29);
                assert!(matches!(test.kind, NodeKind::BinaryExpr { .. }));
                assert!(matches!(then_block.kind, NodeKind::Block(_, _)));
                assert!(matches!(else_block.unwrap().kind, NodeKind::Block(_, _)));
            }
            Err(err) => panic!("Parse error: {err} at {}", err.location),
            _ => panic!("Unexpected AST: {ast:?}"),
        }
    }

    #[test]
    pub fn import_decl() {
        let arena = Bump::new();
        let ast =
            formula_parser::decl("import package::actors::util::{near, flank};", &arena).unwrap();
        let NodeKind::Import(path, items) = ast.kind else {
            panic!()
        };
        assert_eq!(path, &["package", "actors", "util"]);
        assert_eq!(items, &["near", "flank"]);

        let ast = formula_parser::decl("import super::util::near;", &arena).unwrap();
        let NodeKind::Import(path, items) = ast.kind else {
            panic!()
        };
        assert_eq!(path, &["super", "util", "near"]);
        assert!(items.is_empty());
    }

    #[test]
    pub fn aspect_decl() {
        let arena = Bump::new();
        let src = r#"#[accessor(toggle_switch)]
            aspect ToggleSwitch for Wall, Fixture {
                caption: String = "Use",
                #[range(0, 4)] #[read_only]
                state on: bool = false,
                // A field may be named after the keyword.
                state: i32,
            }"#;
        let ast = formula_parser::decl(src, &arena).unwrap();
        let NodeKind::Decl(ASTDecl::Aspect {
            attrs,
            name,
            kinds,
            fields,
            interactions,
            goals,
        }) = ast.kind
        else {
            panic!("{ast:?}")
        };
        assert!(interactions.is_empty());
        assert!(goals.is_none());
        assert_eq!(*name, "ToggleSwitch");
        assert_eq!(*kinds, ["Wall", "Fixture"]);
        assert_eq!(attrs.len(), 1);
        assert_eq!(attrs[0].name, "accessor");
        assert!(matches!(
            attrs[0].args,
            [ASTNode {
                kind: NodeKind::Ident("toggle_switch"),
                ..
            }]
        ));
        let summary: Vec<_> = fields
            .iter()
            .map(|f| {
                let attrs: Vec<_> = f.attrs.iter().map(|a| (a.name, a.args.len())).collect();
                (f.name, f.is_state, f.default.is_some(), attrs)
            })
            .collect();
        assert_eq!(
            summary,
            [
                ("caption", false, true, vec![]),
                ("on", true, true, vec![("range", 2), ("read_only", 0)]),
                ("state", false, false, vec![])
            ]
        );
    }

    #[test]
    pub fn aspect_interactions() {
        let arena = Bump::new();
        let src = r#"aspect ToggleSwitch for Wall {
                caption: String = "Use",
                state on: bool = false,

                interaction use {
                    caption: "Use",
                    perform: { on = !on },
                }
                interaction reset { caption: "Reset", when: on, perform: on = false },
                state presses: i32
            }"#;
        let ast = formula_parser::decl(src, &arena).unwrap();
        let NodeKind::Decl(ASTDecl::Aspect {
            fields,
            interactions,
            ..
        }) = ast.kind
        else {
            panic!("{ast:?}")
        };
        let names: Vec<_> = fields.iter().map(|f| f.name).collect();
        assert_eq!(names, ["caption", "on", "presses"]);
        let summary: Vec<_> = interactions
            .iter()
            .map(|i| (i.name, i.fields.iter().map(|f| f.name).collect::<Vec<_>>()))
            .collect();
        assert_eq!(
            summary,
            [
                ("use", vec!["caption", "perform"]),
                ("reset", vec!["caption", "when", "perform"])
            ]
        );
        assert!(matches!(
            interactions[0].fields[1].value.kind,
            NodeKind::Block(..)
        ));
    }

    /// A node and its descendants, as `Type(field, ...)[child, ...]`.
    fn outline(node: &ASTGoalNode) -> String {
        let fields: Vec<_> = node.fields.iter().map(|f| f.name).collect();
        let children: Vec<_> = node.children.iter().map(|c| outline(c)).collect();
        format!(
            "{}({})[{}]",
            node.type_name,
            fields.join(","),
            children.join(",")
        )
    }

    #[test]
    pub fn goals_block() {
        let arena = Bump::new();
        let src = r#"aspect Guard for Actor {
                speed: f32 = 1,
                goals {
                    FaceToward { target: player(), when: near(self, 2.0), priority: Social },
                    Sequence { looping: true } [
                        Patrol { path: "a.path" },
                        Random [ Pose { clip: "Wave" }, Pose { clip: "Labor", hold: 4, weight: 2, }, ],
                        Unequip,
                    ],
                }
                interaction greet { caption: "Hi", perform: {} }
            }"#;
        let ast = formula_parser::decl(src, &arena).unwrap();
        let NodeKind::Decl(ASTDecl::Aspect {
            fields,
            interactions,
            goals: Some(goals),
            ..
        }) = ast.kind
        else {
            panic!("{ast:?}")
        };
        assert_eq!(fields.len(), 1);
        assert_eq!(interactions.len(), 1);
        let roots: Vec<_> = goals.iter().map(|g| outline(g)).collect();
        assert_eq!(
            roots,
            [
                "FaceToward(target,when,priority)[]",
                "Sequence(looping)[Patrol(path)[],Random()[Pose(clip)[],Pose(clip,hold,weight)[]],\
                 Unequip()[]]"
            ]
        );
        // The node's location covers it, from its type to its last bracket.
        let sequence = goals[1];
        let text = &src[sequence.location.start()..sequence.location.end()];
        assert!(
            text.starts_with("Sequence") && text.ends_with(']'),
            "{text}"
        );

        let twice = "aspect A for Actor { goals { Wait }, goals { Wait } }";
        assert!(formula_parser::decl(twice, &arena).is_err());
    }

    #[test]
    pub fn task_decl() {
        let arena = Bump::new();
        let src = r#"pub task Sweep(area: String, delay: f32 = 1) {
                Sequence [ Wander { area }, Wait { delay: delay } ]
            }"#;
        let ast = formula_parser::decl(src, &arena).unwrap();
        let NodeKind::Decl(ASTDecl::Task {
            name,
            visibility,
            params,
            root,
        }) = ast.kind
        else {
            panic!("{ast:?}")
        };
        assert_eq!(*name, "Sweep");
        assert_eq!(*visibility, DeclVisibility::Public);
        let params: Vec<_> = params
            .iter()
            .map(|p| (p.name, p.default.is_some()))
            .collect();
        assert_eq!(params, [("area", false), ("delay", true)]);
        assert_eq!(outline(root), "Sequence()[Wander(area)[],Wait(delay)[]]");

        let bare = formula_parser::decl("task Converse { Sequence [ Unequip ] }", &arena).unwrap();
        assert!(matches!(
            bare.kind,
            NodeKind::Decl(ASTDecl::Task {
                params: [],
                visibility: DeclVisibility::Private,
                ..
            })
        ));
    }

    #[test]
    pub fn goal_field_shorthand() {
        let arena = Bump::new();
        let src = "task T(area: String) { Wander { area, priority: Social } }";
        let ast = formula_parser::decl(src, &arena).unwrap();
        let NodeKind::Decl(ASTDecl::Task { root, .. }) = ast.kind else {
            panic!("{ast:?}")
        };
        let [area, priority] = root.fields else {
            panic!("{root:?}")
        };
        assert_eq!(area.name, "area");
        assert!(matches!(area.value.kind, NodeKind::Ident("area")));
        assert!(matches!(priority.value.kind, NodeKind::Ident("Social")));
    }

    #[test]
    pub fn goal_node_namespace() {
        let arena = Bump::new();
        let src = "task T { Sequence [ work::Chop { fixture: \"a\" }, Wait ] }";
        let ast = formula_parser::decl(src, &arena).unwrap();
        let NodeKind::Decl(ASTDecl::Task { root, .. }) = ast.kind else {
            panic!("{ast:?}")
        };
        let [chop, wait] = root.children else {
            panic!("{root:?}")
        };
        assert_eq!((chop.namespace, chop.type_name), (Some("work"), "Chop"));
        assert_eq!((wait.namespace, wait.type_name), (None, "Wait"));
    }
}
