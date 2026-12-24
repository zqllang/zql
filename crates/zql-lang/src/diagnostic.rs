use std::fmt::Write as _;

use serde::Serialize;

use crate::plan::Plan;
use crate::span::{Position, Span};

/// Stable diagnostic codes. The hundreds digit names the compiler phase.
pub mod code {
    pub const UNEXPECTED_CHARACTER: &str = "ZQL101";
    pub const UNTERMINATED_STRING: &str = "ZQL102";
    pub const INVALID_NUMBER: &str = "ZQL103";

    pub const UNEXPECTED_TOKEN: &str = "ZQL201";
    pub const MISSING_SEMICOLON: &str = "ZQL202";
    pub const MULTIPLE_STATEMENTS: &str = "ZQL203";
    pub const TOO_DEEP: &str = "ZQL204";

    pub const UNKNOWN_SOURCE: &str = "ZQL301";
    pub const UNKNOWN_ENTITY: &str = "ZQL302";
    pub const UNKNOWN_FIELD: &str = "ZQL303";

    pub const TYPE_MISMATCH: &str = "ZQL401";
    pub const INVALID_OPERATOR: &str = "ZQL402";
    pub const NOT_A_PREDICATE: &str = "ZQL403";

    pub const UNSUPPORTED_QUANTIFIER: &str = "ZQL501";
    pub const UNSUPPORTED_SOURCE: &str = "ZQL502";
    pub const UNSUPPORTED_FIELD: &str = "ZQL503";
    pub const UNSUPPORTED_PREDICATE: &str = "ZQL504";
    pub const MISSING_PREDICATE: &str = "ZQL505";
    pub const RESERVED_CLAUSE: &str = "ZQL506";
}

/// A compiler error with a source location.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    pub code: &'static str,
    pub message: String,
    pub span: Span,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
}

impl Diagnostic {
    #[must_use]
    pub fn new(code: &'static str, span: Span, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            span,
            help: None,
        }
    }

    #[must_use]
    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// Render with a source excerpt, in the style of `rustc`.
    #[must_use]
    pub fn render(&self, source: &str, file: &str) -> String {
        let start = Position::of(source, self.span.start);
        let line_text = source.lines().nth(start.line - 1).unwrap_or("");
        let gutter = start.line.to_string().len();

        // Pad by characters so the caret lines up in a terminal.
        let line_start = source
            .get(..self.span.start)
            .and_then(|before| before.rfind('\n'))
            .map_or(0, |newline| newline + 1);
        let pad = source
            .get(line_start..self.span.start)
            .map_or(0, |text| text.chars().count());
        let width = source
            .get(self.span.start..self.span.end)
            .map_or(1, |text| text.lines().next().unwrap_or("").chars().count())
            .max(1);

        let mut out = String::new();
        let _ = writeln!(out, "error[{}]: {}", self.code, self.message);
        let _ = writeln!(
            out,
            "{:gutter$}--> {file}:{}:{}",
            "", start.line, start.column
        );
        let _ = writeln!(out, "{:gutter$} |", "");
        let _ = writeln!(out, "{} | {line_text}", start.line);
        let _ = writeln!(
            out,
            "{:gutter$} | {}{}",
            "",
            " ".repeat(pad),
            "^".repeat(width)
        );
        if let Some(help) = &self.help {
            let _ = writeln!(out, "{:gutter$} = help: {help}", "");
        }
        out
    }
}

/// Result of compiling a query, in the shape used by `zql check --json` and
/// the JavaScript SDK.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub ok: bool,
    /// Name of the plan, see [`Plan::name`].
    pub plan: Option<&'static str>,
    pub canonical: Option<String>,
    pub diagnostics: Vec<LocatedDiagnostic>,
}

/// A diagnostic with editor positions.
#[derive(Clone, Debug, Serialize)]
pub struct LocatedDiagnostic {
    #[serde(flatten)]
    pub diagnostic: Diagnostic,
    pub start: Position,
    pub end: Position,
}

impl Report {
    #[must_use]
    pub fn compile(source: &str) -> Self {
        let (plan, diagnostics) = match crate::compile(source) {
            Ok(plan) => (Some(plan), Vec::new()),
            Err(diagnostics) => (None, diagnostics),
        };
        Self {
            ok: plan.is_some(),
            plan: plan.map(Plan::name),
            canonical: plan.map(Plan::canonical_text),
            diagnostics: diagnostics
                .into_iter()
                .map(|diagnostic| LocatedDiagnostic {
                    start: Position::of(source, diagnostic.span.start),
                    end: Position::of(source, diagnostic.span.end),
                    diagnostic,
                })
                .collect(),
        }
    }
}
