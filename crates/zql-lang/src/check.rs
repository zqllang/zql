//! Name resolution, type checking and lowering.

use crate::ast::{CompareOp, Expr, ExprKind, Literal, Path, Query};
use crate::catalog::{Field, NOTE, NOTE_FIELDS, QUANTIFIERS, SOURCES, Support, Type};
use crate::diagnostic::{Diagnostic, code};
use crate::plan::Plan;
use crate::span::Span;

const SUPPORTED_PREDICATE: &str = "the supported predicate is `note.unspent = true`";

/// Check a parsed query and lower it to a [`Plan`].
///
/// # Errors
/// Returns every name and type error. If there are none, returns every reason
/// the query cannot be proven.
pub fn check(query: &Query) -> Result<Plan, Vec<Diagnostic>> {
    let mut checker = Checker::default();
    checker.quantifier(query);
    checker.entity(query);
    checker.source(query);

    match &query.predicate {
        Some(predicate) => {
            let ty = checker.expr(predicate);
            if ty.is_some_and(|ty| ty != Type::Bool) {
                checker.errors.push(Diagnostic::new(
                    code::NOT_A_PREDICATE,
                    predicate.span,
                    "`WHERE` needs a Bool expression",
                ));
            }
        }
        None => checker.unsupported.push(
            Diagnostic::new(
                code::MISSING_PREDICATE,
                query.span,
                "a query without `WHERE` cannot be proven",
            )
            .with_help(
                "the circuit always proves the note is unspent; add `WHERE note.unspent = true`",
            ),
        ),
    }

    if !checker.errors.is_empty() {
        return Err(checker.errors);
    }
    // Only judge the predicate's shape when nothing more specific was reported.
    if checker.unsupported.is_empty() {
        if let Some(predicate) = &query.predicate {
            if !is_unspent_predicate(predicate) {
                checker.unsupported.push(
                    Diagnostic::new(
                        code::UNSUPPORTED_PREDICATE,
                        predicate.span,
                        "no circuit proves this predicate",
                    )
                    .with_help(SUPPORTED_PREDICATE),
                );
            }
        }
    }
    if checker.unsupported.is_empty() {
        Ok(Plan::OrchardUnspentNoteExists)
    } else {
        Err(checker.unsupported)
    }
}

/// Matches `note.unspent = true` and `true = note.unspent`. Names are already resolved.
fn is_unspent_predicate(expr: &Expr) -> bool {
    let ExprKind::Compare {
        op: CompareOp::Eq,
        left,
        right,
    } = &expr.kind
    else {
        return false;
    };
    matches!(
        (&left.kind, &right.kind),
        (ExprKind::Path(path), ExprKind::Literal(Literal::Bool(true)))
        | (ExprKind::Literal(Literal::Bool(true)), ExprKind::Path(path))
            if path.text() == "note.unspent"
    )
}

#[derive(Default)]
struct Checker {
    errors: Vec<Diagnostic>,
    unsupported: Vec<Diagnostic>,
}

impl Checker {
    fn quantifier(&mut self, query: &Query) {
        let name = &query.quantifier;
        let upper = name.text.to_ascii_uppercase();
        match QUANTIFIERS.iter().find(|(known, _)| *known == upper) {
            Some((_, Support::Provable)) => {}
            Some((_, Support::Unsupported(reason))) => self.unsupported.push(
                Diagnostic::new(
                    code::UNSUPPORTED_QUANTIFIER,
                    name.span,
                    format!("`{upper}` is not implemented"),
                )
                .with_help(*reason),
            ),
            None => self.errors.push(
                Diagnostic::new(
                    code::UNEXPECTED_TOKEN,
                    name.span,
                    format!("`{}` is not a quantifier", name.text),
                )
                .with_help("the supported quantifier is `EXISTS`"),
            ),
        }
    }

    fn entity(&mut self, query: &Query) {
        if query.entity.text != NOTE {
            self.errors.push(
                Diagnostic::new(
                    code::UNKNOWN_ENTITY,
                    query.entity.span,
                    format!("unknown entity `{}`", query.entity.text),
                )
                .with_help("the only entity is `note`"),
            );
        }
    }

    fn source(&mut self, query: &Query) {
        let path = query.source.text();
        match SOURCES.iter().find(|source| source.path == path) {
            Some(source) => {
                if let Support::Unsupported(reason) = source.support {
                    self.unsupported.push(
                        Diagnostic::new(
                            code::UNSUPPORTED_SOURCE,
                            query.source.span,
                            format!("`{path}` cannot be queried yet"),
                        )
                        .with_help(reason),
                    );
                }
            }
            None => self.errors.push(
                Diagnostic::new(
                    code::UNKNOWN_SOURCE,
                    query.source.span,
                    format!("unknown source `{path}`"),
                )
                .with_help("the supported source is `zcash.orchard`"),
            ),
        }
    }

    /// Type of an expression, or `None` if an error was already reported for it.
    fn expr(&mut self, expr: &Expr) -> Option<Type> {
        match &expr.kind {
            ExprKind::Literal(literal) => Some(match literal {
                Literal::Bool(_) => Type::Bool,
                Literal::Integer(_) => Type::Integer,
                Literal::Str(_) => Type::Str,
            }),
            ExprKind::Path(path) => self.field(path).map(|field| field.ty),
            ExprKind::Compare { op, left, right } => {
                self.compare(*op, left, right, expr.span);
                Some(Type::Bool)
            }
            ExprKind::And(left, right) | ExprKind::Or(left, right) => {
                self.expect_bool(left);
                self.expect_bool(right);
                Some(Type::Bool)
            }
            ExprKind::Not(inner) => {
                self.expect_bool(inner);
                Some(Type::Bool)
            }
        }
    }

    fn expect_bool(&mut self, expr: &Expr) {
        if let Some(ty) = self.expr(expr) {
            if ty != Type::Bool {
                self.errors.push(Diagnostic::new(
                    code::TYPE_MISMATCH,
                    expr.span,
                    format!("expected Bool, found {ty}"),
                ));
            }
        }
    }

    fn compare(&mut self, op: CompareOp, left: &Expr, right: &Expr, span: Span) {
        let (Some(left_ty), Some(right_ty)) = (self.expr(left), self.expr(right)) else {
            return;
        };
        if !left_ty.comparable(right_ty) {
            self.errors.push(Diagnostic::new(
                code::TYPE_MISMATCH,
                span,
                format!("cannot compare {left_ty} with {right_ty}"),
            ));
        } else if op.is_ordering() && !left_ty.is_ordered() {
            self.errors.push(Diagnostic::new(
                code::INVALID_OPERATOR,
                span,
                format!("`{}` is not defined for {left_ty}", op.symbol()),
            ));
        }
    }

    fn field(&mut self, path: &Path) -> Option<&'static Field> {
        let field = match path.segments.as_slice() {
            [entity, field] if entity.text == NOTE => {
                NOTE_FIELDS.iter().find(|known| known.name == field.text)
            }
            _ => None,
        };
        let Some(field) = field else {
            let names: Vec<_> = NOTE_FIELDS
                .iter()
                .map(|field| format!("`note.{}`", field.name))
                .collect();
            self.errors.push(
                Diagnostic::new(
                    code::UNKNOWN_FIELD,
                    path.span,
                    format!("unknown field `{}`", path.text()),
                )
                .with_help(format!("known fields are {}", names.join(", "))),
            );
            return None;
        };
        if let Support::Unsupported(reason) = field.support {
            self.unsupported.push(
                Diagnostic::new(
                    code::UNSUPPORTED_FIELD,
                    path.span,
                    format!("`{}` cannot be used in a proof yet", path.text()),
                )
                .with_help(reason),
            );
        }
        Some(field)
    }
}
