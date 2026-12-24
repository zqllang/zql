/// Most zatoshis that can exist: 21 million ZEC.
pub const MAX_MONEY: u64 = 2_100_000_000_000_000;

/// A query that a proof exists for.
///
/// Every variant must correspond to a statement the proof enforces. Adding a
/// variant means adding a prover and a verifier for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    /// The prover controls an Orchard note that is in the note commitment tree
    /// and whose nullifier is not in the snapshot's nullifier set.
    OrchardUnspentNoteExists,
    /// As above, and that note holds at least `min_value` zatoshis. `min_value`
    /// is between 1 and [`MAX_MONEY`].
    OrchardUnspentNoteWithMinValue { min_value: u64 },
}

impl Plan {
    /// Stable identifier of the proof that the query compiles to.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::OrchardUnspentNoteExists => "orchard-unspent-note-exists",
            Self::OrchardUnspentNoteWithMinValue { .. } => "orchard-unspent-note-with-min-value",
        }
    }

    /// Lower bound on the note value in zatoshis, if the query has one.
    #[must_use]
    pub const fn min_value(self) -> Option<u64> {
        match self {
            Self::OrchardUnspentNoteExists => None,
            Self::OrchardUnspentNoteWithMinValue { min_value } => Some(min_value),
        }
    }

    /// Canonical source text. Two queries with the same plan have the same
    /// canonical text, and compiling the canonical text yields the same plan.
    #[must_use]
    pub fn canonical_text(self) -> String {
        let bound = self
            .min_value()
            .map(|value| format!(" AND note.value >= {value}"))
            .unwrap_or_default();
        format!("PROVE EXISTS note FROM zcash.orchard WHERE note.unspent = true{bound};")
    }
}
