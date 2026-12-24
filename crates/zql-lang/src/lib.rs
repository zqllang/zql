//! The ZQL compiler front end.
//!
//! `source -> tokens -> AST -> checked query -> Plan`
//!
//! The grammar is deliberately wider than the set of queries that can be
//! proven. A query that parses and type-checks but has no proof circuit is
//! rejected with a `ZQL5xx` diagnostic, so nothing unsupported can reach a
//! prover.

pub mod ast;
pub mod catalog;
mod check;
mod diagnostic;
mod lexer;
mod parser;
mod plan;
mod span;

pub use check::check;
pub use diagnostic::{Diagnostic, LocatedDiagnostic, Report, code};
pub use lexer::{Token, TokenKind, lex};
pub use parser::parse;
pub use plan::{MAX_MONEY, Plan};
pub use span::{Position, Span};

/// Version of the language implemented by this crate. Part of every proof statement.
pub const LANGUAGE_VERSION: &str = "0.1";

/// Compile ZQL source to a provable [`Plan`].
///
/// # Errors
/// Returns every diagnostic found in the first phase that fails.
pub fn compile(source: &str) -> Result<Plan, Vec<Diagnostic>> {
    let query = parse(source)?;
    check(&query)
}
