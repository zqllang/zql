//! Name resolution, type checking and lowering.

use crate::ast::{CompareOp, Expr, ExprKind, Literal, Path, Query};
use crate::catalog::{Field, NOTE, NOTE_FIELDS, QUANTIFIERS, SOURCES, Support, Type};
use crate::diagnostic::{Diagnostic, code};
use crate::plan::{MAX_MONEY, Plan};
use crate::span::Span;

const SUPPORTED_PREDICATE: &str = "write `note.unspent = true`, optionally followed by `AND note.value >= ` and an amount in zatoshis";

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
    match &query.predicate {
        Some(predicate) if checker.unsupported.is_empty() => {
            lower(predicate).map_err(|error| vec![error])
        }
        _ => Err(checker.unsupported),
    }
}

/// Lower a checked predicate. It must be a conjunction of `note.unspent = true`
/// and lower bounds on `note.value`.
fn lower(predicate: &Expr) -> Result<Plan, Diagnostic> {
    let mut terms = Vec::new();
    conjuncts(predicate, &mut terms);

    let mut unspent = false;
    let mut min_value = 0;
    for term in terms {
        if is_unspent(term) {
            unspent = true;
        } else if let Some(bound) = value_lower_bound(term) {
            if bound > MAX_MONEY {
                return Err(Diagnostic::new(
                    code::UNSUPPORTED_PREDICATE,
                    term.span,
                    "no note can hold more than 21 million ZEC",
                )
                .with_help("amounts are in zatoshis; 1 ZEC is 100_000_000 zatoshis"));
            }
            min_value = min_value.max(bound);
        } else {
            return Err(unsupported(term));
        }
    }
    if !unspent {
        return Err(unsupported(predicate));
    }
    Ok(match min_value {
        0 => Plan::OrchardUnspentNoteExists,
        min_value => Plan::OrchardUnspentNoteWithMinValue { min_value },
    })
}

fn unsupported(expr: &Expr) -> Diagnostic {
    Diagnostic::new(
        code::UNSUPPORTED_PREDICATE,
        expr.span,
        "no circuit proves this predicate",
    )
    .with_help(SUPPORTED_PREDICATE)
}

fn conjuncts<'a>(expr: &'a Expr, terms: &mut Vec<&'a Expr>) {
    if let ExprKind::And(left, right) = &expr.kind {
        conjuncts(left, terms);
        conjuncts(right, terms);
    } else {
        terms.push(expr);
    }
}

/// Matches `note.unspent = true` and `true = note.unspent`. Names are already resolved.
fn is_unspent(expr: &Expr) -> bool {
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

/// The least value allowed by `note.value >= n`, `note.value > n` and their
/// mirrored spellings.
fn value_lower_bound(expr: &Expr) -> Option<u64> {
    let ExprKind::Compare { op, left, right } = &expr.kind else {
        return None;
    };
    let (path, literal, inclusive) = match (op, &left.kind, &right.kind) {
        (CompareOp::GreaterEq, ExprKind::Path(path), ExprKind::Literal(literal))
        | (CompareOp::LessEq, ExprKind::Literal(literal), ExprKind::Path(path)) => {
            (path, literal, true)
        }
        (CompareOp::Greater, ExprKind::Path(path), ExprKind::Literal(literal))
        | (CompareOp::Less, ExprKind::Literal(literal), ExprKind::Path(path)) => {
            (path, literal, false)
        }
        _ => return None,
    };
    match literal {
        Literal::Integer(bound) if path.text() == "note.value" => {
            // Saturating is safe: the caller rejects bounds above `MAX_MONEY`.
            Some(if inclusive {
                *bound
            } else {
                bound.saturating_add(1)
            })
        }
        _ => None,
    }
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
