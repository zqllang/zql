//! ZQL proof artifacts.
//!
//! This crate defines what a ZQL proof says ([`Statement`]), how it is stored
//! ([`Artifact`]) and how it is checked ([`Verifier`]). It contains no
//! cryptographic constructions of its own: the circuit, the Halo 2 verifier
//! and the signature scheme come from ZAIR and `orchard`.

mod artifact;
mod chain;
mod snapshot;
mod statement;
mod verify;

pub use artifact::{Artifact, ArtifactError, FORMAT, FORMAT_VERSION, MAX_ARTIFACT_BYTES, Proof};
pub use chain::{ChainError, ChainState};
pub use snapshot::{Network, OrchardSnapshot, Snapshot, pinned_snapshots};
pub use statement::{MAX_CHALLENGE_BYTES, Statement};
pub use verify::{Claim, SnapshotTrust, Verifier, VerifyError};
