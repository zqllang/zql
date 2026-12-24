use serde::{Deserialize, Serialize};
use thiserror::Error;
use zql_lang::LANGUAGE_VERSION;

use crate::snapshot::Snapshot;
use crate::value_bound::ValueBound;

pub const FORMAT: &str = "zql-proof";
pub const FORMAT_VERSION: u32 = 1;

/// Artifacts are about 20 KB. The limit bounds work on hostile input.
pub const MAX_ARTIFACT_BYTES: usize = 256 * 1024;

/// A self-describing proof file. Everything in it is public.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Artifact {
    pub format: String,
    pub version: u32,
    pub language: String,
    /// Canonical query text.
    pub query: String,
    pub snapshot: Snapshot,
    /// Text chosen by the verifier and signed by the prover.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub challenge: Option<String>,
    pub proof: Proof,
}

/// Output of ZAIR's Orchard claim circuit and the signature over it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proof {
    /// Halo 2 proof.
    #[serde(with = "hex::serde")]
    pub zkproof: Vec<u8>,
    /// Re-randomized spend validating key.
    #[serde(with = "hex::serde")]
    pub rk: [u8; 32],
    /// Pedersen commitment to the note value. Hiding.
    #[serde(with = "hex::serde")]
    pub cv: [u8; 32],
    /// Nullifier scoped to this statement (ZAIR's "airdrop nullifier").
    #[serde(with = "hex::serde")]
    pub nullifier: [u8; 32],
    #[serde(with = "hex::serde")]
    pub spend_auth_sig: [u8; 64],
    /// Present exactly when the query has a lower bound on the note value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_bound: Option<ValueBound>,
}

#[derive(Debug, Error)]
pub enum ArtifactError {
    #[error("proof file is larger than {MAX_ARTIFACT_BYTES} bytes")]
    TooLarge,
    #[error("not a valid ZQL proof file: {0}")]
    Malformed(#[from] serde_json::Error),
    #[error("unsupported format `{0}` version {1}")]
    UnsupportedFormat(String, u32),
    #[error("proof uses ZQL {0}, this verifier implements {LANGUAGE_VERSION}")]
    UnsupportedLanguage(String),
}

impl Artifact {
    #[must_use]
    pub fn new(query: &str, snapshot: Snapshot, challenge: Option<String>, proof: Proof) -> Self {
        Self {
            format: FORMAT.to_owned(),
            version: FORMAT_VERSION,
            language: LANGUAGE_VERSION.to_owned(),
            query: query.to_owned(),
            snapshot,
            challenge,
            proof,
        }
    }

    /// Parse a proof file and check that this version can interpret it.
    ///
    /// # Errors
    /// Fails if the file is oversized, malformed or from another version.
    pub fn from_json(json: &str) -> Result<Self, ArtifactError> {
        if json.len() > MAX_ARTIFACT_BYTES {
            return Err(ArtifactError::TooLarge);
        }
        let artifact: Self = serde_json::from_str(json)?;
        if artifact.format != FORMAT || artifact.version != FORMAT_VERSION {
            return Err(ArtifactError::UnsupportedFormat(
                artifact.format,
                artifact.version,
            ));
        }
        if artifact.language != LANGUAGE_VERSION {
            return Err(ArtifactError::UnsupportedLanguage(artifact.language));
        }
        Ok(artifact)
    }
}
