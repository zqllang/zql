use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Network {
    Mainnet,
    Testnet,
}

impl Network {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Mainnet => "mainnet",
            Self::Testnet => "testnet",
        }
    }
}

impl fmt::Display for Network {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Public commitment to the state of a shielded pool at one block.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub network: Network,
    /// Inclusive block height.
    pub height: u64,
    /// Block hash in the byte order used by explorers.
    #[serde(with = "hex::serde")]
    pub block_hash: [u8; 32],
    /// Block timestamp in Unix seconds.
    pub block_time: u64,
    pub orchard: OrchardSnapshot,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrchardSnapshot {
    /// Root of the note commitment tree. Can be checked against any full node.
    #[serde(with = "hex::serde")]
    pub note_commitment_root: [u8; 32],
    /// Root of ZAIR's gap tree over the sorted nullifier set. Not a consensus
    /// value: checking it means rebuilding the tree.
    #[serde(with = "hex::serde")]
    pub nullifier_gap_root: [u8; 32],
    /// Number of nullifiers revealed up to `height`.
    pub nullifier_count: u64,
    /// BLAKE2b-256 of the sorted nullifiers, 32 bytes each.
    #[serde(with = "hex::serde")]
    pub nullifier_set_hash: [u8; 32],
}

/// Snapshots shipped with this release. They were built with `zql snapshot
/// build` and can be reproduced with it.
///
/// # Panics
/// Never in practice: the embedded file is parsed by a unit test.
#[must_use]
pub fn pinned_snapshots() -> Vec<Snapshot> {
    serde_json::from_str(include_str!("../../../snapshots/pinned.json"))
        .expect("pinned snapshots are valid JSON")
}

#[cfg(test)]
mod tests {
    #[test]
    fn pinned_snapshots_parse() {
        let _ = super::pinned_snapshots();
    }
}
