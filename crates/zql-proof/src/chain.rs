use incrementalmerkletree::frontier::CommitmentTree;
use orchard::NOTE_COMMITMENT_TREE_DEPTH;
use orchard::tree::MerkleHashOrchard;
use thiserror::Error;

use crate::snapshot::Snapshot;

/// Consensus state at one block, as reported by a lightwalletd `TreeState`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChainState {
    pub block_hash: [u8; 32],
    pub block_time: u64,
    pub note_commitment_root: [u8; 32],
    /// Number of notes ever added. Each Orchard action adds one note and
    /// reveals one nullifier, so this is also the number of nullifiers.
    pub commitments: u64,
}

#[derive(Debug, Error)]
pub enum ChainError {
    #[error("unreadable tree state: {0}")]
    Malformed(&'static str),
    #[error("{0} does not match the chain")]
    Mismatch(&'static str),
}

impl ChainState {
    /// Decode the `hash`, `time` and `orchardTree` fields of a `TreeState`.
    ///
    /// The root is computed from the tree frontier, not taken on trust.
    ///
    /// # Errors
    /// Fails if a field is not valid hex or not a commitment tree.
    pub fn parse(hash: &str, time: u64, orchard_tree: &str) -> Result<Self, ChainError> {
        let mut block_hash = [0; 32];
        hex::decode_to_slice(hash, &mut block_hash)
            .map_err(|_| ChainError::Malformed("block hash"))?;
        let bytes =
            hex::decode(orchard_tree).map_err(|_| ChainError::Malformed("commitment tree"))?;
        let tree = read_tree(&bytes).ok_or(ChainError::Malformed("commitment tree"))?;
        Ok(Self {
            block_hash,
            block_time: time,
            note_commitment_root: tree.root().to_bytes(),
            commitments: tree.size() as u64,
        })
    }

    /// Check a snapshot's consensus values: block hash, time, note commitment
    /// root and nullifier count. The gap root is not a consensus value and
    /// needs the full nullifier set.
    ///
    /// # Errors
    /// Names the first value that differs.
    pub fn check(&self, snapshot: &Snapshot) -> Result<(), ChainError> {
        let checks = [
            ("block hash", self.block_hash == snapshot.block_hash),
            ("block time", self.block_time == snapshot.block_time),
            (
                "note commitment root",
                self.note_commitment_root == snapshot.orchard.note_commitment_root,
            ),
            (
                "nullifier count",
                self.commitments == snapshot.orchard.nullifier_count,
            ),
        ];
        match checks.iter().find(|(_, matches)| !matches) {
            Some((name, _)) => Err(ChainError::Mismatch(name)),
            None => Ok(()),
        }
    }
}

const DEPTH: u8 = NOTE_COMMITMENT_TREE_DEPTH as u8;

/// Decode zcashd's `CommitmentTree` serialization: an optional left leaf, an
/// optional right leaf, and a length-prefixed list of optional parents.
fn read_tree(mut bytes: &[u8]) -> Option<CommitmentTree<MerkleHashOrchard, DEPTH>> {
    let left = read_node(&mut bytes)?;
    let right = read_node(&mut bytes)?;
    // The length is a CompactSize. One byte is enough, as a tree has at most 31 parents.
    let count = take_byte(&mut bytes)?;
    let parents = (0..count)
        .map(|_| read_node(&mut bytes))
        .collect::<Option<Vec<_>>>()?;
    if !bytes.is_empty() {
        return None;
    }
    CommitmentTree::from_parts(left, right, parents).ok()
}

/// `None` if the input is malformed, `Some(None)` if the node is absent.
fn read_node(bytes: &mut &[u8]) -> Option<Option<MerkleHashOrchard>> {
    match take_byte(bytes)? {
        0 => Some(None),
        1 => {
            let (node, rest) = bytes.split_first_chunk::<32>()?;
            *bytes = rest;
            Option::from(MerkleHashOrchard::from_bytes(node)).map(Some)
        }
        _ => None,
    }
}

fn take_byte(bytes: &mut &[u8]) -> Option<u8> {
    let (first, rest) = bytes.split_first()?;
    *bytes = rest;
    Some(*first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::pinned_snapshots;

    /// `GetTreeState` for testnet block 4,300,000, from testnet.zec.rocks.
    const STATE: &str = include_str!("../tests/fixtures/treestate-4300000.json");

    fn state() -> (String, u64, String) {
        let state: serde_json::Value = serde_json::from_str(STATE).unwrap();
        let text = |key: &str| state[key].as_str().unwrap().to_owned();
        (
            text("hash"),
            state["time"].as_u64().unwrap(),
            text("orchardTree"),
        )
    }

    #[test]
    fn real_tree_state_matches_the_pinned_snapshot() {
        let (hash, time, tree) = state();
        let chain = ChainState::parse(&hash, time, &tree).unwrap();
        let mut snapshot = pinned_snapshots()
            .into_iter()
            .find(|snapshot| snapshot.height == 4_300_000)
            .unwrap();
        chain.check(&snapshot).unwrap();

        snapshot.orchard.note_commitment_root[0] ^= 1;
        let error = chain.check(&snapshot).unwrap_err();
        assert!(matches!(
            error,
            ChainError::Mismatch("note commitment root")
        ));
    }

    #[test]
    fn rejects_malformed_trees() {
        let (hash, time, tree) = state();
        let truncated = &tree[..tree.len() - 2];
        for bad in ["", "zz", "02", "000020", truncated, &format!("{tree}00")] {
            assert!(ChainState::parse(&hash, time, bad).is_err(), "{bad}");
        }
        assert!(ChainState::parse("00", time, &tree).is_err());
    }
}
