//! Local side of ZQL: building chain snapshots and generating proofs.
//!
//! Key material is only ever passed to in-process functions. The network peer
//! is a lightwalletd server, which sees the requested block range and the
//! caller's IP address, but no keys.

mod prove;
mod snapshot;
mod value_bound;
mod wallet;

pub use prove::{ProveError, ProveRequest, ProveStage, prove};
pub use snapshot::{
    BuiltSnapshot, NullifierSet, SnapshotError, build_snapshot, check_against_chain,
    default_lightwalletd,
};
pub use wallet::{WalletError, WalletSeed};

/// Install the TLS provider. Call once before any function that uses the network.
///
/// # Errors
/// Fails if a different provider is already installed.
pub fn init_tls() -> Result<(), String> {
    zair_sdk::install_default_crypto_provider().map_err(|error| error.to_string())
}
