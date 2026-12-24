use crate::diagnostic::{Diagnostic, code};
use crate::span::Span;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenKind {
    // Keywords, matched case-insensitively.
    Prove,
    From,
    Where,
    And,
    Or,
    Not,
    True,
    False,

    /// Any other word, with its source spelling.
    Ident(String),
    Integer(u64),
    Str(String),

    Dot,
    Semicolon,
    LeftParen,
    RightParen,
    Eq,
    NotEq,
    Less,
    LessEq,
    Greater,
    GreaterEq,

    Eof,
}

impl TokenKind {
    /// How the token is named in "expected X, found Y" messages.
    #[must_use]
    pub fn describe(&self) -> String {
        match self {
            Self::Prove => "`PROVE`".into(),
            Self::From => "`FROM`".into(),
            Self::Where => "`WHERE`".into(),
            Self::And => "`AND`".into(),
            Self::Or => "`OR`".into(),
            Self::Not => "`NOT`".into(),
            Self::True => "`true`".into(),
            Self::False => "`false`".into(),
            Self::Ident(name) => format!("`{name}`"),
            Self::Integer(value) => format!("`{value}`"),
            Self::Str(_) => "a string".into(),
            Self::Dot => "`.`".into(),
            Self::Semicolon => "`;`".into(),
            Self::LeftParen => "`(`".into(),
            Self::RightParen => "`)`".into(),
            Self::Eq => "`=`".into(),
            Self::NotEq => "`!=`".into(),
            Self::Less => "`<`".into(),
            Self::LessEq => "`<=`".into(),
            Self::Greater => "`>`".into(),
            Self::GreaterEq => "`>=`".into(),
            Self::Eof => "end of input".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

/// Split source into tokens. The result always ends with [`TokenKind::Eof`].
///
/// # Errors
/// Returns one diagnostic per invalid character, number or string.
pub fn lex(source: &str) -> Result<Vec<Token>, Vec<Diagnostic>> {
    let mut lexer = Lexer {
        source,
        offset: 0,
        tokens: Vec::new(),
        errors: Vec::new(),
    };
    lexer.run();
    if lexer.errors.is_empty() {
        Ok(lexer.tokens)
    } else {
        Err(lexer.errors)
    }
}

struct Lexer<'a> {
    source: &'a str,
    offset: usize,
    tokens: Vec<Token>,
    errors: Vec<Diagnostic>,
}

impl Lexer<'_> {
    fn peek(&self) -> Option<char> {
        self.source[self.offset..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.offset += ch.len_utf8();
        Some(ch)
    }

    fn eat(&mut self, expected: char) -> bool {
        let matched = self.peek() == Some(expected);
        if matched {
            self.offset += expected.len_utf8();
        }
        matched
    }

    fn eat_while(&mut self, accept: impl Fn(char) -> bool) {
        while self.peek().is_some_and(&accept) {
            self.bump();
        }
    }

    fn run(&mut self) {
        loop {
            self.eat_while(char::is_whitespace);
            if self.source[self.offset..].starts_with("--") {
                self.eat_while(|ch| ch != '\n');
                continue;
            }
            let start = self.offset;
            let Some(ch) = self.bump() else {
                self.push(TokenKind::Eof, start);
                return;
            };
            match ch {
                '.' => self.push(TokenKind::Dot, start),
                ';' => self.push(TokenKind::Semicolon, start),
                '(' => self.push(TokenKind::LeftParen, start),
                ')' => self.push(TokenKind::RightParen, start),
                '=' => self.push(TokenKind::Eq, start),
                '!' if self.eat('=') => self.push(TokenKind::NotEq, start),
                '<' if self.eat('=') => self.push(TokenKind::LessEq, start),
                '<' if self.eat('>') => self.push(TokenKind::NotEq, start),
                '<' => self.push(TokenKind::Less, start),
                '>' if self.eat('=') => self.push(TokenKind::GreaterEq, start),
                '>' => self.push(TokenKind::Greater, start),
                '\'' => self.string(start),
                '0'..='9' => self.number(start),
                'a'..='z' | 'A'..='Z' | '_' => self.word(start),
                _ => self.errors.push(Diagnostic::new(
                    code::UNEXPECTED_CHARACTER,
                    Span::new(start, self.offset),
                    format!("unexpected character `{}`", ch.escape_debug()),
                )),
            }
        }
    }

    fn push(&mut self, kind: TokenKind, start: usize) {
        self.tokens.push(Token {
            kind,
            span: Span::new(start, self.offset),
        });
    }

    fn word(&mut self, start: usize) {
        self.eat_while(|ch| ch.is_ascii_alphanumeric() || ch == '_');
        let text = &self.source[start..self.offset];
        let kind = match text.to_ascii_uppercase().as_str() {
            "PROVE" => TokenKind::Prove,
            "FROM" => TokenKind::From,
            "WHERE" => TokenKind::Where,
            "AND" => TokenKind::And,
            "OR" => TokenKind::Or,
            "NOT" => TokenKind::Not,
            "TRUE" => TokenKind::True,
            "FALSE" => TokenKind::False,
            _ => TokenKind::Ident(text.to_owned()),
        };
        self.push(kind, start);
    }

    fn number(&mut self, start: usize) {
        self.eat_while(|ch| ch.is_ascii_alphanumeric() || ch == '_');
        let text = self.source[start..self.offset].replace('_', "");
        match text.parse() {
            Ok(value) => self.push(TokenKind::Integer(value), start),
            Err(_) => self.errors.push(
                Diagnostic::new(
                    code::INVALID_NUMBER,
                    Span::new(start, self.offset),
                    "invalid integer literal",
                )
                .with_help("integers are unsigned decimal values below 2^64"),
            ),
        }
    }

    fn string(&mut self, start: usize) {
        self.eat_while(|ch| ch != '\'' && ch != '\n');
        if self.eat('\'') {
            let text = self.source[start + 1..self.offset - 1].to_owned();
            self.push(TokenKind::Str(text), start);
        } else {
            self.errors.push(Diagnostic::new(
                code::UNTERMINATED_STRING,
                Span::new(start, self.offset),
                "unterminated string literal",
            ));
        }
    }
}
