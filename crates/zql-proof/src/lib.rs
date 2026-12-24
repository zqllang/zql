//! ZQL proof artifacts.
//!
//! This crate defines what a ZQL proof says ([`Statement`]), how it is stored
//! ([`Artifact`]) and how it is checked ([`Verifier`]). The
//! circuits, the Halo 2 verifier and the signature schemes come from ZAIR and
//! `orchard`. ZQL adds how they are bound to a statement ([`Statement`]) and how
//! two of them combine to bound a note's value ([`ValueBound`]).

mod artifact;
mod chain;
mod snapshot;
mod statement;
mod value_bound;
mod verify;

pub use artifact::{Artifact, ArtifactError, FORMAT, FORMAT_VERSION, MAX_ARTIFACT_BYTES, Proof};
pub use chain::{ChainError, ChainState};
pub use snapshot::{Network, OrchardSnapshot, Snapshot, pinned_snapshots};
pub use statement::{MAX_CHALLENGE_BYTES, Statement};
pub use value_bound::{ActionKey, ValueBound};
pub use verify::{Claim, SnapshotTrust, Verifier, VerifyError};
