use serde::Serialize;

/// A query that a proof circuit exists for.
///
/// Every variant must correspond to a statement the circuit enforces. Adding a
/// variant means adding a prover and a verifier for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Plan {
    /// The prover controls an Orchard note that is in the note commitment tree
    /// and whose nullifier is not in the snapshot's nullifier set.
    OrchardUnspentNoteExists,
}

impl Plan {
    /// Canonical source text. Two queries with the same plan have the same
    /// canonical text, and compiling the canonical text yields the same plan.
    #[must_use]
    pub const fn canonical_text(self) -> &'static str {
        match self {
            Self::OrchardUnspentNoteExists => {
                "PROVE EXISTS note FROM zcash.orchard WHERE note.unspent = true;"
            }
        }
    }
}
