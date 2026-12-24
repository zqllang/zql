use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use blake2b_simd::Params;
use zair_core::base::hash_message;
use zql_lang::{LANGUAGE_VERSION, Plan};

use crate::snapshot::Snapshot;

const DIGEST_PERSONALIZATION: &[u8; 16] = b"ZQL_Statement_v1";
const TARGET_PREFIX: &str = "ZQL1:";
const PRESENTATION_TAG: &[u8] = b"ZQL_Presentation_v1";

/// Longest challenge a verifier can ask a prover to sign.
pub const MAX_CHALLENGE_BYTES: usize = 256;

/// What a proof is about: a compiled query evaluated against a snapshot.
///
/// The statement digest reaches the proof in two places:
///
/// 1. [`target_id`](Self::target_id) is a constant of ZAIR's Orchard circuit, so
///    it changes the verifying key. A proof made for one statement does not
///    verify for another.
/// 2. [`message_hash`](Self::message_hash) is covered by the spend
///    authorization signature.
#[derive(Clone, Copy, Debug)]
pub struct Statement<'a> {
    pub plan: Plan,
    pub snapshot: &'a Snapshot,
}

impl Statement<'_> {
    /// BLAKE2b-256 over the length-prefixed statement fields.
    #[must_use]
    pub fn digest(&self) -> [u8; 32] {
        let snapshot = self.snapshot;
        let height = snapshot.height.to_le_bytes();
        let query = self.plan.canonical_text();
        let fields: [&[u8]; 7] = [
            LANGUAGE_VERSION.as_bytes(),
            query.as_bytes(),
            snapshot.network.as_str().as_bytes(),
            &height,
            &snapshot.block_hash,
            &snapshot.orchard.note_commitment_root,
            &snapshot.orchard.nullifier_gap_root,
        ];
        let mut state = Params::new()
            .hash_length(32)
            .personal(DIGEST_PERSONALIZATION)
            .to_state();
        for field in fields {
            state.update(&(field.len() as u64).to_le_bytes());
            state.update(field);
        }
        let mut digest = [0; 32];
        digest.copy_from_slice(state.finalize().as_bytes());
        digest
    }

    /// ZAIR target identifier: a prefix and the first 160 bits of the digest.
    ///
    /// ZAIR allows at most 32 bytes of UTF-8. The prefix keeps the value
    /// distinct from `z.cash:Orchard`, the domain of real Zcash nullifiers.
    #[must_use]
    pub fn target_id(&self) -> String {
        format!(
            "{TARGET_PREFIX}{}",
            URL_SAFE_NO_PAD.encode(&self.digest()[..20])
        )
    }

    /// Hash of the message signed by the spend authorizing key.
    #[must_use]
    pub fn message_hash(&self, challenge: Option<&str>) -> [u8; 32] {
        let mut message = PRESENTATION_TAG.to_vec();
        message.extend_from_slice(&self.digest());
        match challenge {
            None => message.push(0),
            Some(challenge) => {
                message.push(1);
                message.extend_from_slice(&(challenge.len() as u64).to_le_bytes());
                message.extend_from_slice(challenge.as_bytes());
            }
        }
        hash_message(&message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::{Network, OrchardSnapshot};

    fn snapshot() -> Snapshot {
        Snapshot {
            network: Network::Testnet,
            height: 7,
            block_hash: [1; 32],
            block_time: 0,
            orchard: OrchardSnapshot {
                note_commitment_root: [2; 32],
                nullifier_gap_root: [3; 32],
                nullifier_count: 0,
                nullifier_set_hash: [4; 32],
            },
        }
    }

    fn target(snapshot: &Snapshot) -> String {
        let plan = Plan::OrchardUnspentNoteExists;
        Statement { plan, snapshot }.target_id()
    }

    #[test]
    fn target_id_fits_zair_limits() {
        let id = target(&snapshot());
        assert!(
            id.len() <= 32 && id.is_ascii() && id.starts_with("ZQL1:"),
            "{id}"
        );
    }

    #[test]
    fn every_bound_snapshot_field_changes_the_target() {
        let edits: [fn(&mut Snapshot); 5] = [
            |s| s.network = Network::Mainnet,
            |s| s.height += 1,
            |s| s.block_hash[31] ^= 1,
            |s| s.orchard.note_commitment_root[0] ^= 1,
            |s| s.orchard.nullifier_gap_root[0] ^= 1,
        ];
        let original = target(&snapshot());
        for edit in edits {
            let mut edited = snapshot();
            edit(&mut edited);
            assert_ne!(target(&edited), original);
        }
    }

    #[test]
    fn challenges_are_unambiguous() {
        let snapshot = snapshot();
        let plan = Plan::OrchardUnspentNoteExists;
        let statement = Statement {
            plan,
            snapshot: &snapshot,
        };
        assert_ne!(
            statement.message_hash(None),
            statement.message_hash(Some(""))
        );
        assert_ne!(
            statement.message_hash(Some("a")),
            statement.message_hash(Some("b"))
        );
    }
}
