use crate::ast::{CompareOp, Expr, ExprKind, Literal, Name, Path, Query};
use crate::diagnostic::{Diagnostic, code};
use crate::lexer::{Token, TokenKind, lex};
use crate::span::Span;

/// Nesting limit, so hostile input cannot exhaust the stack.
const MAX_DEPTH: usize = 64;

/// Limit on `AND`/`OR` operators. Chains build left-deep trees that later
/// phases walk recursively.
const MAX_CONNECTIVES: usize = 256;

/// Clauses reserved for later language versions.
const RESERVED_CLAUSES: [&str; 6] = ["AT", "GROUP", "HAVING", "LIMIT", "ORDER", "REVEAL"];

type Result<T> = std::result::Result<T, Diagnostic>;

/// Parse exactly one query.
///
/// # Errors
/// Returns all lexical errors, or the first syntax error.
pub fn parse(source: &str) -> std::result::Result<Query, Vec<Diagnostic>> {
    let tokens = lex(source)?;
    let mut parser = Parser {
        tokens,
        index: 0,
        depth: 0,
        connectives: 0,
    };
    parser.program().map_err(|error| vec![error])
}

struct Parser {
    tokens: Vec<Token>,
    index: usize,
    depth: usize,
    connectives: usize,
}

impl Parser {
    fn peek(&self) -> &Token {
        // `lex` always ends with Eof and `advance` never moves past it.
        &self.tokens[self.index]
    }

    fn advance(&mut self) -> Token {
        let token = self.peek().clone();
        if token.kind != TokenKind::Eof {
            self.index += 1;
        }
        token
    }

    fn eat(&mut self, kind: &TokenKind) -> bool {
        let matched = self.peek().kind == *kind;
        if matched {
            self.advance();
        }
        matched
    }

    fn unexpected(&self, expected: &str) -> Diagnostic {
        let token = self.peek();
        Diagnostic::new(
            code::UNEXPECTED_TOKEN,
            token.span,
            format!("expected {expected}, found {}", token.kind.describe()),
        )
    }

    fn expect(&mut self, kind: &TokenKind) -> Result<Token> {
        if self.peek().kind == *kind {
            Ok(self.advance())
        } else {
            Err(self.unexpected(&kind.describe()))
        }
    }

    fn name(&mut self, expected: &str) -> Result<Name> {
        let token = self.peek().clone();
        if let TokenKind::Ident(text) = token.kind {
            self.advance();
            Ok(Name {
                text,
                span: token.span,
            })
        } else {
            Err(self.unexpected(expected))
        }
    }

    fn program(&mut self) -> Result<Query> {
        let query = self.query()?;
        self.reject_reserved_clause()?;

        if !self.eat(&TokenKind::Semicolon) {
            if self.peek().kind == TokenKind::Eof {
                let end = query.span.end;
                return Err(Diagnostic::new(
                    code::MISSING_SEMICOLON,
                    Span::new(end, end),
                    "expected `;` at the end of the query",
                ));
            }
            return Err(self.unexpected("`;`"));
        }
        if self.peek().kind != TokenKind::Eof {
            return Err(Diagnostic::new(
                code::MULTIPLE_STATEMENTS,
                self.peek().span,
                "only one query is allowed per program",
            )
            .with_help("each query produces its own proof; compile them separately"));
        }
        Ok(query)
    }

    fn query(&mut self) -> Result<Query> {
        let start = self.expect(&TokenKind::Prove)?.span;
        let quantifier = self.name("a quantifier such as `EXISTS`")?;
        let entity = self.name("an entity such as `note`")?;
        self.expect(&TokenKind::From)?;
        let source = self.path("a source such as `zcash.orchard`")?;
        let mut span = start.to(source.span);

        self.reject_reserved_clause()?;
        let predicate = if self.eat(&TokenKind::Where) {
            let expr = self.expr()?;
            span = span.to(expr.span);
            Some(expr)
        } else {
            None
        };
        Ok(Query {
            quantifier,
            entity,
            source,
            predicate,
            span,
        })
    }

    fn reject_reserved_clause(&self) -> Result<()> {
        let token = self.peek();
        if let TokenKind::Ident(text) = &token.kind {
            let upper = text.to_ascii_uppercase();
            if RESERVED_CLAUSES.contains(&upper.as_str()) {
                let error = Diagnostic::new(
                    code::RESERVED_CLAUSE,
                    token.span,
                    format!("`{upper}` is reserved but not implemented"),
                );
                return Err(if upper == "AT" {
                    error.with_help(
                        "the snapshot is chosen when proving, with `zql prove --snapshot`",
                    )
                } else {
                    error
                });
            }
        }
        Ok(())
    }

    fn path(&mut self, expected: &str) -> Result<Path> {
        let first = self.name(expected)?;
        let mut span = first.span;
        let mut segments = vec![first];
        while self.eat(&TokenKind::Dot) {
            let segment = self.name("a name after `.`")?;
            span = span.to(segment.span);
            segments.push(segment);
        }
        Ok(Path { segments, span })
    }

    fn expr(&mut self) -> Result<Expr> {
        self.nested(|parser| {
            let mut left = parser.conjunction()?;
            while parser.eat(&TokenKind::Or) {
                parser.count_connective()?;
                let right = parser.conjunction()?;
                left = Expr {
                    span: left.span.to(right.span),
                    kind: ExprKind::Or(Box::new(left), Box::new(right)),
                };
            }
            Ok(left)
        })
    }

    fn conjunction(&mut self) -> Result<Expr> {
        let mut left = self.negation()?;
        while self.eat(&TokenKind::And) {
            self.count_connective()?;
            let right = self.negation()?;
            left = Expr {
                span: left.span.to(right.span),
                kind: ExprKind::And(Box::new(left), Box::new(right)),
            };
        }
        Ok(left)
    }

    fn negation(&mut self) -> Result<Expr> {
        let start = self.peek().span;
        if self.eat(&TokenKind::Not) {
            let inner = self.nested(Self::negation)?;
            return Ok(Expr {
                span: start.to(inner.span),
                kind: ExprKind::Not(Box::new(inner)),
            });
        }
        self.comparison()
    }

    fn comparison(&mut self) -> Result<Expr> {
        let left = self.operand()?;
        let op = match self.peek().kind {
            TokenKind::Eq => CompareOp::Eq,
            TokenKind::NotEq => CompareOp::NotEq,
            TokenKind::Less => CompareOp::Less,
            TokenKind::LessEq => CompareOp::LessEq,
            TokenKind::Greater => CompareOp::Greater,
            TokenKind::GreaterEq => CompareOp::GreaterEq,
            _ => return Ok(left),
        };
        self.advance();
        let right = self.operand()?;
        Ok(Expr {
            span: left.span.to(right.span),
            kind: ExprKind::Compare {
                op,
                left: Box::new(left),
                right: Box::new(right),
            },
        })
    }

    fn operand(&mut self) -> Result<Expr> {
        let token = self.peek().clone();
        let literal = match token.kind {
            TokenKind::True => Literal::Bool(true),
            TokenKind::False => Literal::Bool(false),
            TokenKind::Integer(value) => Literal::Integer(value),
            TokenKind::Str(text) => Literal::Str(text),
            TokenKind::LeftParen => {
                self.advance();
                let mut inner = self.expr()?;
                let close = self.expect(&TokenKind::RightParen)?;
                inner.span = token.span.to(close.span);
                return Ok(inner);
            }
            _ => {
                let path = self.path("a field or a value")?;
                return Ok(Expr {
                    span: path.span,
                    kind: ExprKind::Path(path),
                });
            }
        };
        self.advance();
        Ok(Expr {
            kind: ExprKind::Literal(literal),
            span: token.span,
        })
    }

    fn count_connective(&mut self) -> Result<()> {
        self.connectives += 1;
        if self.connectives > MAX_CONNECTIVES {
            return Err(Diagnostic::new(
                code::TOO_DEEP,
                self.peek().span,
                format!("expression has more than {MAX_CONNECTIVES} `AND`/`OR` operators"),
            ));
        }
        Ok(())
    }

    fn nested<T>(&mut self, parse: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        if self.depth >= MAX_DEPTH {
            return Err(Diagnostic::new(
                code::TOO_DEEP,
                self.peek().span,
                format!("expression is nested more than {MAX_DEPTH} levels deep"),
            ));
        }
        self.depth += 1;
        let result = parse(self);
        self.depth -= 1;
        result
    }
}
