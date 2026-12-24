//! What the type checker knows about: sources, entities, fields, and which of
//! them a proof circuit exists for.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Bool,
    /// Zatoshis.
    Amount,
    BlockHeight,
    Integer,
    Str,
}

impl Type {
    #[must_use]
    pub const fn is_ordered(self) -> bool {
        matches!(self, Self::Amount | Self::BlockHeight | Self::Integer)
    }

    /// Whether two operands of these types can be compared. Integer literals
    /// adopt the type of the field they are compared with.
    #[must_use]
    pub fn comparable(self, other: Self) -> bool {
        self == other
            || (self.is_ordered() && other == Self::Integer)
            || (self == Self::Integer && other.is_ordered())
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Bool => "Bool",
            Self::Amount => "Amount",
            Self::BlockHeight => "BlockHeight",
            Self::Integer => "Integer",
            Self::Str => "String",
        })
    }
}

/// Whether the compiler can lower something to a proof.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
    Provable,
    /// Recognised, with the reason it cannot be proven.
    Unsupported(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct Source {
    pub path: &'static str,
    pub support: Support,
}

#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub name: &'static str,
    pub ty: Type,
    pub support: Support,
}

pub const QUANTIFIERS: [(&str, Support); 4] = [
    ("EXISTS", Support::Provable),
    (
        "ALL",
        Support::Unsupported("no circuit proves a statement about every note"),
    ),
    (
        "COUNT",
        Support::Unsupported("no circuit aggregates over notes"),
    ),
    (
        "SUM",
        Support::Unsupported("no circuit aggregates over notes"),
    ),
];

pub const SOURCES: [Source; 3] = [
    Source {
        path: "zcash.orchard",
        support: Support::Provable,
    },
    Source {
        path: "zcash.sapling",
        support: Support::Unsupported(
            "ZAIR's Sapling circuit needs a trusted setup, and no ceremony has been run for ZQL",
        ),
    },
    Source {
        path: "zcash.ironwood",
        support: Support::Unsupported(
            "ZAIR does not scan or build witnesses for the Ironwood pool",
        ),
    },
];

/// The only entity in language version 0.1.
pub const NOTE: &str = "note";

pub const NOTE_FIELDS: [Field; 3] = [
    Field {
        name: "unspent",
        ty: Type::Bool,
        support: Support::Provable,
    },
    Field {
        name: "value",
        ty: Type::Amount,
        support: Support::Unsupported("the circuit commits to the value but cannot compare it"),
    },
    Field {
        name: "height",
        ty: Type::BlockHeight,
        support: Support::Unsupported("the circuit does not constrain when a note was received"),
    },
];
