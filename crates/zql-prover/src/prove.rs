use thiserror::Error;
use zair_core::schema::config::{
    AirdropConfiguration, AirdropNetwork, OrchardSnapshot, ValueCommitmentScheme,
};
use zair_sdk::api::claims::GapTreeMode;
use zair_sdk::api::key::{KeyError, derive_ufvk_from_seed};
use zair_sdk::api::prove::{ProveError as ZairProveError, generate_claim_proofs_from_bytes};
use zair_sdk::api::scan::{ScanError, airdrop_claim_from_config};
use zair_sdk::api::sign::{ResolvedMessageHashes, SignError, sign_claim_submission_from_bytes};
use zair_sdk::common::to_zcash_network;
use zql_lang::Plan;
use zql_proof::{
    Artifact, MAX_CHALLENGE_BYTES, Network, Proof, Snapshot, SnapshotTrust, Statement, Verifier,
    VerifyError,
};

use crate::snapshot::{NullifierSet, SnapshotError};
use crate::value_bound::{OpenedValue, prove_value_bound};
use crate::wallet::WalletSeed;

pub struct ProveRequest<'a> {
    pub plan: Plan,
    pub snapshot: &'a Snapshot,
    pub nullifiers: &'a NullifierSet,
    /// Serialized gap tree. ZAIR checks its root against the snapshot.
    pub gap_tree: &'a [u8],
    pub seed: &'a WalletSeed,
    /// ZIP 32 account index.
    pub account: u32,
    /// Height to start scanning from. Notes received earlier are not found.
    pub birthday: u64,
    pub challenge: Option<String>,
    pub lightwalletd: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProveStage {
    ScanningChain,
    Proving,
    Verifying,
}

#[derive(Debug, Error)]
pub enum ProveError {
    #[error("the challenge is longer than {MAX_CHALLENGE_BYTES} bytes")]
    ChallengeTooLong,
    #[error("the wallet birthday {birthday} is above the snapshot height {height}")]
    BirthdayAfterSnapshot { birthday: u64, height: u64 },
    #[error(transparent)]
    Snapshot(#[from] SnapshotError),
    #[error("cannot derive wallet keys: {0}")]
    Key(#[from] KeyError),
    #[error("cannot scan the wallet: {0}")]
    Scan(#[from] ScanError),
    #[error(
        "this account has no unspent Orchard note of at least {min_value} zatoshis at height \
         {height} that was received at or after height {birthday}"
    )]
    NoEligibleNote {
        height: u64,
        birthday: u64,
        min_value: u64,
    },
    #[error("cannot generate the proof: {0}")]
    Prove(#[from] ZairProveError),
    #[error("cannot sign the proof: {0}")]
    Sign(#[from] SignError),
    #[error("ZAIR returned an incomplete proof")]
    IncompleteProof,
    #[error("the generated proof does not verify: {0}")]
    SelfCheck(#[from] VerifyError),
}

/// Prove a compiled query with a note from the caller's wallet.
///
/// The returned artifact has already passed verification.
///
/// # Errors
/// Fails if the nullifier set does not match the snapshot, the wallet has no
/// eligible note, or any proving step fails.
pub async fn prove(
    request: ProveRequest<'_>,
    on_stage: impl Fn(ProveStage),
) -> Result<Artifact, ProveError> {
    let ProveRequest {
        plan,
        snapshot,
        challenge,
        birthday,
        account,
        ..
    } = request;
    let height = snapshot.height;
    if challenge
        .as_ref()
        .is_some_and(|text| text.len() > MAX_CHALLENGE_BYTES)
    {
        return Err(ProveError::ChallengeTooLong);
    }
    if birthday > height {
        return Err(ProveError::BirthdayAfterSnapshot { birthday, height });
    }

    // Cheap check first. The gap tree root is compared during the scan.
    request.nullifiers.check_hash(snapshot)?;

    let statement = Statement { plan, snapshot };
    let config = zair_config(snapshot, statement.target_id());

    // Scanning needs only the viewing key.
    on_stage(ProveStage::ScanningChain);
    let seed = request.seed.bytes();
    let ufvk = derive_ufvk_from_seed(to_zcash_network(config.network), account, seed)?;
    let mut inputs = airdrop_claim_from_config(
        Some(request.lightwalletd.to_owned()),
        &[],
        &request.nullifiers.to_bytes(),
        &ufvk,
        birthday,
        &config,
        GapTreeMode::None,
        None,
        Some(request.gap_tree),
    )
    .await?;
    let min_value = plan.min_value();
    inputs
        .orchard_claim_input
        .retain(|input| input.private_inputs.value >= min_value.unwrap_or(0));
    // `EXISTS` needs one witness. Proving more would reveal how many there are.
    inputs.orchard_claim_input.truncate(1);
    let Some(note) = inputs.orchard_claim_input.first() else {
        return Err(ProveError::NoEligibleNote {
            height,
            birthday,
            min_value: min_value.unwrap_or(0),
        });
    };
    let note_value = note.private_inputs.value;

    on_stage(ProveStage::Proving);
    let params = Some(Verifier::params_bytes());
    let (proofs, secrets) =
        generate_claim_proofs_from_bytes(inputs, seed, account, None, params, &config).await?;
    let note_rcv = secrets.orchard.first().and_then(|secret| secret.rcv);
    let message_hash = statement.message_hash(challenge.as_deref());
    let messages = ResolvedMessageHashes {
        shared: Some(message_hash),
        ..ResolvedMessageHashes::default()
    };
    let submission =
        sign_claim_submission_from_bytes(proofs, secrets, seed, account, &config, &messages)
            .await?;
    let claim = submission
        .orchard
        .into_iter()
        .next()
        .ok_or(ProveError::IncompleteProof)?;

    let cv = claim.cv.ok_or(ProveError::IncompleteProof)?;
    let value_bound = match min_value {
        None => None,
        Some(min) => {
            let note = OpenedValue {
                value: note_value,
                cv,
                rcv: note_rcv.ok_or(ProveError::IncompleteProof)?,
            };
            let bound =
                tokio::task::spawn_blocking(move || prove_value_bound(&note, min, &message_hash))
                    .await
                    .map_err(SnapshotError::Worker)?;
            Some(bound.ok_or(ProveError::IncompleteProof)?)
        }
    };

    let artifact = Artifact::new(
        &plan.canonical_text(),
        snapshot.clone(),
        challenge,
        Proof {
            zkproof: claim.zkproof,
            rk: claim.rk,
            cv,
            nullifier: claim.airdrop_nullifier.into(),
            spend_auth_sig: claim.spend_auth_sig,
            value_bound,
        },
    );

    on_stage(ProveStage::Verifying);
    let trust = SnapshotTrust::only(vec![snapshot.clone()]);
    Verifier::new().verify(&artifact, &trust, artifact.challenge.as_deref())?;
    Ok(artifact)
}

fn zair_config(snapshot: &Snapshot, target_id: String) -> AirdropConfiguration {
    let network = match snapshot.network {
        Network::Mainnet => AirdropNetwork::Mainnet,
        Network::Testnet => AirdropNetwork::Testnet,
    };
    let orchard = OrchardSnapshot {
        note_commitment_root: snapshot.orchard.note_commitment_root,
        nullifier_gap_root: snapshot.orchard.nullifier_gap_root,
        target_id,
        value_commitment_scheme: ValueCommitmentScheme::Native,
    };
    AirdropConfiguration::new(network, snapshot.height, None, Some(orchard))
}
