use std::sync::OnceLock;

use halo2_proofs::poly::commitment::Params;
use pasta_curves::vesta;
use serde::Serialize;
use thiserror::Error;
use zair_core::base::{Nullifier, Pool, signature_digest};
use zair_orchard_proofs::{
    ValueCommitmentScheme, hash_orchard_proof_fields, read_params_from_bytes, verify_claim_proof,
    verify_signature,
};
use zql_lang::{Diagnostic, compile};

use crate::artifact::Artifact;
use crate::snapshot::{Snapshot, pinned_snapshots};
use crate::statement::{MAX_CHALLENGE_BYTES, Statement};
use crate::value_bound::ActionKey;

/// The value commitment ZQL proofs expose. It hides the note value.
const SCHEME: ValueCommitmentScheme = ValueCommitmentScheme::Native;

/// Which snapshots a verifier accepts.
///
/// A proof only means something relative to a snapshot. Anyone can invent roots
/// and prove a statement about them, so the verifier must decide which roots
/// describe the real chain.
#[derive(Clone, Debug)]
pub struct SnapshotTrust {
    trusted: Vec<Snapshot>,
}

impl SnapshotTrust {
    /// Accept the snapshots pinned in this release.
    #[must_use]
    pub fn pinned() -> Self {
        Self {
            trusted: pinned_snapshots(),
        }
    }

    /// Accept only the given snapshots. The caller vouches for them.
    #[must_use]
    pub const fn only(trusted: Vec<Snapshot>) -> Self {
        Self { trusted }
    }

    fn accepts(&self, snapshot: &Snapshot) -> bool {
        self.trusted.contains(snapshot)
    }
}

/// Public facts established by a successful verification.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Claim {
    pub query: String,
    /// The note holds at least this many zatoshis, if the query asks for that.
    pub min_value: Option<u64>,
    pub snapshot: Snapshot,
    pub challenge: Option<String>,
    /// Digest of the statement the proof is bound to.
    #[serde(with = "hex::serde")]
    pub statement_digest: [u8; 32],
    /// Same note and same statement give the same nullifier.
    #[serde(with = "hex::serde")]
    pub nullifier: [u8; 32],
}

#[derive(Debug, Error)]
pub enum VerifyError {
    #[error("the query in the proof does not compile: {}", .0.first().map_or("", |d| &d.message))]
    Query(Vec<Diagnostic>),
    #[error("the query in the proof is not in canonical form")]
    QueryNotCanonical,
    #[error("the challenge is longer than {MAX_CHALLENGE_BYTES} bytes")]
    ChallengeTooLong,
    #[error("the proof does not answer the expected challenge")]
    ChallengeMismatch,
    #[error("the snapshot at {} height {} is not trusted by this verifier", .0.network, .0.height)]
    UntrustedSnapshot(Box<Snapshot>),
    #[error("the zero-knowledge proof is invalid")]
    InvalidProof,
    #[error("the proof of the minimum note value is missing or not called for by the query")]
    ValueBoundMismatch,
    #[error("the proof of the minimum note value is invalid")]
    InvalidValueBound,
    #[error("the spend authorization signature is invalid")]
    InvalidSignature,
}

/// Halo 2 parameters for the circuit size, as written by `Params::write`.
///
/// They come from hashing to the curve and involve no secret or trusted setup.
/// They are stored because deriving them is slow in a browser. A test checks
/// that the file equals the derived parameters.
const PARAMS: &[u8] = include_bytes!("../halo2-params-k12.bin");

/// Verifies proof artifacts. Creating one decodes the Halo 2 parameters, so
/// reuse it when checking several proofs.
pub struct Verifier {
    params: Params<vesta::Affine>,
    /// Key of the Orchard Action circuit. Only queries with a lower bound on
    /// the note value need it, and building it takes a while.
    action_key: OnceLock<ActionKey>,
}

impl Default for Verifier {
    fn default() -> Self {
        Self::new()
    }
}

impl Verifier {
    /// # Panics
    /// Never in practice: the embedded parameters are covered by a test.
    #[must_use]
    pub fn new() -> Self {
        Self {
            params: read_params_from_bytes(PARAMS).expect("embedded parameters are valid"),
            action_key: OnceLock::new(),
        }
    }

    /// The Halo 2 parameters in ZAIR's file format, for the prover.
    #[must_use]
    pub const fn params_bytes() -> &'static [u8] {
        PARAMS
    }

    /// Verify an artifact.
    ///
    /// `expected_challenge` is the challenge this verifier issued, if any. When
    /// it is `None`, the challenge in the artifact is reported in the returned
    /// [`Claim`] but not judged.
    ///
    /// # Errors
    /// Fails unless the query compiles, the snapshot is trusted, the challenge
    /// matches, and both the proof and the signature are valid.
    pub fn verify(
        &self,
        artifact: &Artifact,
        trust: &SnapshotTrust,
        expected_challenge: Option<&str>,
    ) -> Result<Claim, VerifyError> {
        let plan = compile(&artifact.query).map_err(VerifyError::Query)?;
        if artifact.query != plan.canonical_text() {
            return Err(VerifyError::QueryNotCanonical);
        }
        if artifact.proof.value_bound.is_some() != plan.min_value().is_some() {
            return Err(VerifyError::ValueBoundMismatch);
        }
        let challenge = artifact.challenge.as_deref();
        if challenge.is_some_and(|text| text.len() > MAX_CHALLENGE_BYTES) {
            return Err(VerifyError::ChallengeTooLong);
        }
        if expected_challenge.is_some() && challenge != expected_challenge {
            return Err(VerifyError::ChallengeMismatch);
        }
        if !trust.accepts(&artifact.snapshot) {
            return Err(VerifyError::UntrustedSnapshot(Box::new(
                artifact.snapshot.clone(),
            )));
        }

        // Rebuild every public input from the statement, never from the proof.
        let statement = Statement {
            plan,
            snapshot: &artifact.snapshot,
        };
        let target_id = statement.target_id();
        let message_hash = statement.message_hash(challenge);
        let proof = &artifact.proof;
        let orchard = &artifact.snapshot.orchard;
        verify_claim_proof(
            &self.params,
            &proof.zkproof,
            &Some(proof.cv),
            &None,
            &None,
            &proof.nullifier,
            &proof.rk,
            &orchard.note_commitment_root,
            &orchard.nullifier_gap_root,
            SCHEME,
            target_id.as_bytes(),
        )
        .map_err(|_| VerifyError::InvalidProof)?;

        let proof_hash = hash_orchard_proof_fields(
            &proof.zkproof,
            &proof.rk,
            Some(proof.cv),
            None,
            None,
            Nullifier::new(proof.nullifier),
        )
        .map_err(|_| VerifyError::InvalidProof)?;
        let digest = signature_digest(
            Pool::Orchard,
            target_id.as_bytes(),
            &proof_hash,
            &message_hash,
        )
        .map_err(|_| VerifyError::InvalidSignature)?;
        verify_signature(proof.rk, proof.spend_auth_sig, &digest)
            .map_err(|_| VerifyError::InvalidSignature)?;

        if let (Some(bound), Some(min)) = (&proof.value_bound, plan.min_value()) {
            let key = self.action_key.get_or_init(ActionKey::build);
            bound
                .verify(key, min, &proof.cv, &message_hash)
                .ok_or(VerifyError::InvalidValueBound)?;
        }

        Ok(Claim {
            query: artifact.query.clone(),
            min_value: plan.min_value(),
            snapshot: artifact.snapshot.clone(),
            challenge: artifact.challenge.clone(),
            statement_digest: statement.digest(),
            nullifier: proof.nullifier,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_params_equal_derived_params() {
        let k = zair_orchard_proofs::k_for_scheme(SCHEME);
        let mut derived = Vec::new();
        Params::<vesta::Affine>::new(k).write(&mut derived).unwrap();
        assert!(derived == PARAMS);
    }
}
