//! Verification of a real proof, and rejection of altered ones.
//!
//! The fixture was made with `zql prove` from a note on the Zcash testnet. The
//! wallet is the public BIP 39 test vector `abandon ... art`, so the fixture
//! shows that the software works, not that anyone in particular owns funds.

use std::sync::LazyLock;

use zql_proof::{
    Artifact, ArtifactError, Snapshot, SnapshotTrust, ValueBound, Verifier, VerifyError,
};

const FIXTURE: &str = include_str!("fixtures/testnet-4300000.json");
const CHALLENGE: &str = "zql end-to-end test";
/// Same note, with `AND note.value >= 10000000`.
const MIN_VALUE_FIXTURE: &str = include_str!("fixtures/testnet-4300000-min-value.json");

static VERIFIER: LazyLock<Verifier> = LazyLock::new(Verifier::new);

fn fixture() -> Artifact {
    Artifact::from_json(FIXTURE).unwrap()
}

fn min_value_fixture() -> Artifact {
    Artifact::from_json(MIN_VALUE_FIXTURE).unwrap()
}

fn verify(artifact: &Artifact) -> Result<(), VerifyError> {
    VERIFIER
        .verify(artifact, &SnapshotTrust::pinned(), None)
        .map(|_| ())
}

/// Verify with the artifact's own snapshot trusted, as an attacker would want.
fn verify_trusting_itself(artifact: &Artifact) -> Result<(), VerifyError> {
    let trust = SnapshotTrust::only(vec![artifact.snapshot.clone()]);
    VERIFIER.verify(artifact, &trust, None).map(|_| ())
}

#[test]
fn accepts_a_real_proof() {
    let artifact = fixture();
    let claim = VERIFIER
        .verify(&artifact, &SnapshotTrust::pinned(), Some(CHALLENGE))
        .unwrap();
    assert_eq!(claim.query, artifact.query);
    assert_eq!(claim.snapshot.height, 4_300_000);
    assert_eq!(claim.nullifier, artifact.proof.nullifier);
}

#[test]
fn rejects_a_changed_proof() {
    let len = fixture().proof.zkproof.len();
    for index in [0, 31, len / 3, len / 2, len - 1] {
        let mut artifact = fixture();
        artifact.proof.zkproof[index] ^= 1;
        assert!(
            matches!(verify(&artifact), Err(VerifyError::InvalidProof)),
            "byte {index}"
        );
    }
    let mut truncated = fixture();
    truncated.proof.zkproof.truncate(len / 2);
    assert!(matches!(verify(&truncated), Err(VerifyError::InvalidProof)));
    let mut empty = fixture();
    empty.proof.zkproof.clear();
    assert!(matches!(verify(&empty), Err(VerifyError::InvalidProof)));
}

#[test]
fn rejects_trailing_proof_bytes() {
    // Halo 2 ignores trailing bytes. The signature covers them.
    let mut artifact = fixture();
    artifact.proof.zkproof.push(0);
    assert!(matches!(
        verify(&artifact),
        Err(VerifyError::InvalidSignature)
    ));
}

#[test]
fn rejects_changed_public_inputs() {
    let edits: [fn(&mut Artifact); 3] = [
        |a| a.proof.nullifier[0] ^= 1,
        |a| a.proof.rk[0] ^= 1,
        |a| a.proof.cv[0] ^= 1,
    ];
    for edit in edits {
        let mut artifact = fixture();
        edit(&mut artifact);
        assert!(matches!(verify(&artifact), Err(VerifyError::InvalidProof)));
    }
}

#[test]
fn degenerate_points_are_errors_not_panics() {
    let edits: [fn(&mut Artifact); 6] = [
        |a| a.proof.rk = [0; 32],
        |a| a.proof.cv = [0; 32],
        |a| a.proof.value_bound.as_mut().unwrap().rk = [0; 32],
        |a| a.proof.value_bound.as_mut().unwrap().cv = [0; 32],
        |a| a.proof.value_bound.as_mut().unwrap().rk = [0xff; 32],
        |a| a.proof.value_bound.as_mut().unwrap().cv = [0xff; 32],
    ];
    for edit in edits {
        let mut artifact = min_value_fixture();
        edit(&mut artifact);
        assert!(verify(&artifact).is_err());
    }
}

#[test]
fn accepts_a_real_minimum_value_proof() {
    let claim = VERIFIER
        .verify(
            &min_value_fixture(),
            &SnapshotTrust::pinned(),
            Some("zql minimum value test"),
        )
        .unwrap();
    assert!(claim.query.ends_with("AND note.value >= 10000000;"));
    // The nullifier depends on the statement, so the two proofs are not linkable.
    assert_ne!(claim.nullifier, fixture().proof.nullifier);
}

#[test]
fn rejects_a_changed_value_bound() {
    let edits: [fn(&mut ValueBound); 8] = [
        |b| b.zkproof[100] ^= 1,
        |b| b.zkproof.push(0),
        |b| b.zkproof.clear(),
        |b| b.cv[0] ^= 1,
        |b| b.nullifier[0] ^= 1,
        |b| b.rk[0] ^= 1,
        |b| b.cmx[0] ^= 1,
        |b| b.binding_sig[40] ^= 1,
    ];
    for (index, edit) in edits.into_iter().enumerate() {
        let mut artifact = min_value_fixture();
        edit(artifact.proof.value_bound.as_mut().unwrap());
        assert!(
            matches!(verify(&artifact), Err(VerifyError::InvalidValueBound)),
            "edit {index}"
        );
    }
}

#[test]
fn a_minimum_value_cannot_be_raised_or_dropped() {
    // Raising the amount changes the statement, so the claim proof fails.
    let mut raised = min_value_fixture();
    raised.query = raised.query.replace("10000000", "20000000");
    assert!(matches!(verify(&raised), Err(VerifyError::InvalidProof)));

    // The query says a bound is needed.
    let mut missing = min_value_fixture();
    missing.proof.value_bound = None;
    assert!(matches!(
        verify(&missing),
        Err(VerifyError::ValueBoundMismatch)
    ));

    // A plain proof cannot carry one that nobody would look at.
    let mut surplus = fixture();
    surplus.proof.value_bound = min_value_fixture().proof.value_bound;
    assert!(matches!(
        verify(&surplus),
        Err(VerifyError::ValueBoundMismatch)
    ));

    // Nor be passed off as a proof about an amount.
    surplus.query = min_value_fixture().query;
    assert!(matches!(verify(&surplus), Err(VerifyError::InvalidProof)));
}

#[test]
fn rejects_a_changed_signature_or_challenge() {
    let mut signature = fixture();
    signature.proof.spend_auth_sig[40] ^= 1;
    assert!(matches!(
        verify(&signature),
        Err(VerifyError::InvalidSignature)
    ));

    for challenge in [None, Some(String::new()), Some("other".to_owned())] {
        let mut artifact = fixture();
        artifact.challenge = challenge;
        assert!(matches!(
            verify(&artifact),
            Err(VerifyError::InvalidSignature)
        ));
    }
    let wrong = VERIFIER.verify(
        &fixture(),
        &SnapshotTrust::pinned(),
        Some("another verifier"),
    );
    assert!(matches!(wrong, Err(VerifyError::ChallengeMismatch)));
}

#[test]
fn rejects_untrusted_snapshots() {
    let edits: [fn(&mut Snapshot); 7] = [
        |s| s.height += 1,
        |s| s.block_hash[0] ^= 1,
        |s| s.block_time += 1,
        |s| s.orchard.note_commitment_root[0] ^= 1,
        |s| s.orchard.nullifier_gap_root[0] ^= 1,
        |s| s.orchard.nullifier_count -= 1,
        |s| s.orchard.nullifier_set_hash[0] ^= 1,
    ];
    for edit in edits {
        let mut artifact = fixture();
        edit(&mut artifact.snapshot);
        assert!(matches!(
            verify(&artifact),
            Err(VerifyError::UntrustedSnapshot(_))
        ));
    }
}

#[test]
fn proof_is_bound_to_its_snapshot() {
    // Even a verifier that trusts the altered snapshot must reject the proof.
    // Height and block hash are not circuit inputs; only the target id covers them.
    let edits: [fn(&mut Snapshot); 4] = [
        |s| s.height += 1,
        |s| s.block_hash[0] ^= 1,
        |s| s.orchard.note_commitment_root[0] ^= 1,
        |s| s.orchard.nullifier_gap_root[0] ^= 1,
    ];
    for edit in edits {
        let mut artifact = fixture();
        edit(&mut artifact.snapshot);
        assert!(matches!(
            verify_trusting_itself(&artifact),
            Err(VerifyError::InvalidProof)
        ));
    }
    assert!(verify_trusting_itself(&fixture()).is_ok());
}

#[test]
fn proof_does_not_verify_for_another_pinned_snapshot() {
    let mut artifact = fixture();
    artifact.snapshot = zql_proof::pinned_snapshots()
        .into_iter()
        .find(|snapshot| snapshot.height != artifact.snapshot.height)
        .unwrap();
    assert!(matches!(verify(&artifact), Err(VerifyError::InvalidProof)));
}

#[test]
fn rejects_other_queries() {
    let mut unsupported = fixture();
    unsupported.query = unsupported.query.replace("unspent = true", "height >= 100");
    assert!(matches!(verify(&unsupported), Err(VerifyError::Query(_))));

    let mut respelled = fixture();
    respelled.query = respelled.query.to_lowercase();
    assert!(matches!(
        verify(&respelled),
        Err(VerifyError::QueryNotCanonical)
    ));
}

#[test]
fn rejects_malformed_files() {
    let extra = FIXTURE.replacen("\"format\"", "\"note\": 1, \"format\"", 1);
    for bad in [
        "",
        "{}",
        "[]",
        "null",
        &FIXTURE[..FIXTURE.len() / 2],
        &extra,
    ] {
        assert!(matches!(
            Artifact::from_json(bad),
            Err(ArtifactError::Malformed(_))
        ));
    }
    let version = FIXTURE.replacen("\"version\": 1", "\"version\": 2", 1);
    assert!(matches!(
        Artifact::from_json(&version),
        Err(ArtifactError::UnsupportedFormat(..))
    ));
    let language = FIXTURE.replacen("\"language\": \"0.1\"", "\"language\": \"9.9\"", 1);
    assert!(matches!(
        Artifact::from_json(&language),
        Err(ArtifactError::UnsupportedLanguage(_))
    ));
    let huge = " ".repeat(300 * 1024) + FIXTURE;
    assert!(matches!(
        Artifact::from_json(&huge),
        Err(ArtifactError::TooLarge)
    ));
}
