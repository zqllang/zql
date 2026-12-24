//! Proof that a note is worth at least a public amount.
//!
//! ZAIR's claim proof exposes `cv`, a commitment to the note value `v`. This
//! module checks that `v >= min` the way Zcash checks that a transaction
//! balances. Think of spending the note, paying `min`, and keeping the rest:
//!
//! 1. An Orchard Action proof, with spends disabled, shows that a second
//!    commitment `cv_rest` commits to `-rest` for some `rest` in `0..2^64`.
//!    Disabling spends forces the Action's own input value to zero.
//! 2. A binding signature shows knowledge of the discrete logarithm of
//!    `cv + cv_rest - min * V` to the base `R`, which is only possible if
//!    `v - rest - min = 0`.
//!
//! The claim circuit constrains `v` to 64 bits too, so nothing wraps around the
//! group order and `v = min + rest >= min`. Only `min` is revealed.
//!
//! Both parts are Zcash's own code from the `orchard` crate: the Action circuit
//! and the RedPallas binding signature. Combining them with a ZAIR claim is
//! specific to ZQL and has not been audited.

use halo2_proofs::pasta::group::GroupEncoding as _;
use halo2_proofs::pasta::group::ff::PrimeField as _;
use halo2_proofs::pasta::{arithmetic::CurveAffine as _, pallas, vesta};
use halo2_proofs::plonk::{self, SingleVerifier};
use halo2_proofs::poly::commitment::Params;
use halo2_proofs::transcript::Blake2bRead;
use orchard::Anchor;
use orchard::circuit::Circuit;
use orchard::primitives::redpallas::{Binding, Signature, VerificationKey};
use orchard::value::{NoteValue, ValueCommitTrapdoor, ValueCommitment};
use serde::{Deserialize, Serialize};

/// `Params::new(11)`, the public parameters of the Orchard Action circuit.
/// Deriving them takes many seconds in WebAssembly.
const PARAMS: &[u8] = include_bytes!("../halo2-params-k11.bin");

const MESSAGE_PERSONALIZATION: &[u8; 16] = b"ZQL_ValueBound_1";

/// Verifying key of the Orchard Action circuit.
///
/// Equivalent to `orchard::circuit::VerifyingKey`, which always derives the
/// parameters itself.
pub struct ActionKey {
    params: Params<vesta::Affine>,
    key: plonk::VerifyingKey<vesta::Affine>,
}

impl ActionKey {
    /// # Panics
    /// Never in practice: the embedded parameters are covered by a test.
    #[must_use]
    pub fn build() -> Self {
        let params = Params::read(&mut &PARAMS[..]).expect("embedded parameters are valid");
        let key = plonk::keygen_vk(&params, &Circuit::default())
            .expect("the Action circuit fits its parameters");
        Self { params, key }
    }
}

/// Shows that the value committed to by a claim proof is at least some amount.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValueBound {
    /// Orchard Action proof.
    #[serde(with = "hex::serde")]
    pub zkproof: Vec<u8>,
    /// Commitment to minus the difference between the note value and the bound.
    #[serde(with = "hex::serde")]
    pub cv: [u8; 32],
    /// Nullifier of the Action's zero-value dummy input. Random.
    #[serde(with = "hex::serde")]
    pub nullifier: [u8; 32],
    /// Spend validating key of the dummy input. Random.
    #[serde(with = "hex::serde")]
    pub rk: [u8; 32],
    /// Commitment to the Action's output note, which is never published. Random.
    #[serde(with = "hex::serde")]
    pub cmx: [u8; 32],
    #[serde(with = "hex::serde")]
    pub binding_sig: [u8; 64],
}

impl ValueBound {
    /// The message signed by the binding key. It ties this proof to one claim,
    /// statement and challenge.
    ///
    /// `message_hash` is [`Statement::message_hash`](crate::Statement::message_hash)
    /// and `claim_cv` the value commitment of the claim proof.
    #[must_use]
    pub fn message(&self, message_hash: &[u8; 32], claim_cv: &[u8; 32]) -> [u8; 32] {
        let mut state = blake2b_simd::Params::new()
            .hash_length(32)
            .personal(MESSAGE_PERSONALIZATION)
            .to_state();
        // Every field but the last has a fixed length.
        for field in [
            message_hash,
            claim_cv,
            &self.cv,
            &self.nullifier,
            &self.rk,
            &self.cmx,
        ] {
            state.update(field);
        }
        state.update(&self.zkproof);
        let mut message = [0; 32];
        message.copy_from_slice(state.finalize().as_bytes());
        message
    }

    /// Check that `claim_cv` commits to at least `min` zatoshis. Returns `None`
    /// if that is not proven.
    ///
    /// This is one part of [`Verifier::verify`](crate::Verifier::verify). It means
    /// nothing unless the claim proof that `claim_cv` belongs to is also valid.
    #[must_use]
    pub fn verify(
        &self,
        key: &ActionKey,
        min: u64,
        claim_cv: &[u8; 32],
        message_hash: &[u8; 32],
    ) -> Option<()> {
        let cv = Option::<ValueCommitment>::from(ValueCommitment::from_bytes(&self.cv))?;
        self.verify_action(key, &cv)?;

        let note_value = Option::<ValueCommitment>::from(ValueCommitment::from_bytes(claim_cv))?;
        let no_blinding =
            Option::<ValueCommitTrapdoor>::from(ValueCommitTrapdoor::from_bytes([0; 32]))?;
        let min = ValueCommitment::derive(
            NoteValue::from_raw(min) - NoteValue::from_raw(0),
            no_blinding,
        );
        let binding_key = (note_value + &cv - min).to_bytes();
        VerificationKey::<Binding>::try_from(binding_key)
            .ok()?
            .verify(
                &self.message(message_hash, claim_cv),
                &Signature::from(self.binding_sig),
            )
            .ok()
    }

    /// Verify the Action proof. The caller has no say in the anchor and flags:
    /// spends are always disabled.
    fn verify_action(&self, key: &ActionKey, cv: &ValueCommitment) -> Option<()> {
        // Fails for the identity, which has no coordinates.
        let rk = Option::<pallas::Affine>::from(pallas::Affine::from_bytes(&self.rk))?;
        let rk = Option::<halo2_proofs::arithmetic::Coordinates<_>>::from(rk.coordinates())?;
        let (spends_enabled, outputs_enabled) = (pallas::Base::zero(), pallas::Base::one());
        // Order defined by the Orchard Action circuit.
        let instance = [
            base(&Anchor::empty_tree().to_bytes())?,
            cv.x(),
            cv.y(),
            base(&self.nullifier)?,
            *rk.x(),
            *rk.y(),
            base(&self.cmx)?,
            spends_enabled,
            outputs_enabled,
        ];
        plonk::verify_proof(
            &key.params,
            &key.key,
            SingleVerifier::new(&key.params),
            &[&[&instance]],
            &mut Blake2bRead::init(&self.zkproof[..]),
        )
        .ok()
    }
}

/// Decode a canonical field element.
fn base(bytes: &[u8; 32]) -> Option<pallas::Base> {
    Option::from(pallas::Base::from_repr(*bytes))
}

#[cfg(test)]
mod tests {
    use orchard::Proof;
    use orchard::circuit::{Instance, VerifyingKey};
    use orchard::note::{ExtractedNoteCommitment, Nullifier};

    use super::*;
    use crate::Artifact;

    #[test]
    fn embedded_params_equal_derived_params() {
        let mut derived = Vec::new();
        Params::<vesta::Affine>::new(11)
            .write(&mut derived)
            .unwrap();
        assert!(derived == PARAMS);
    }

    /// The Action verification above must agree with the `orchard` crate's own.
    #[test]
    fn action_verification_matches_orchard() {
        let fixture = include_str!("../tests/fixtures/testnet-4300000-min-value.json");
        let bound = Artifact::from_json(fixture)
            .unwrap()
            .proof
            .value_bound
            .unwrap();
        let (ours, theirs) = (ActionKey::build(), VerifyingKey::build());
        let orchard_accepts = |bound: &ValueBound, spends: bool, outputs: bool| {
            let instance = Instance::from_parts(
                Anchor::empty_tree(),
                ValueCommitment::from_bytes(&bound.cv).unwrap(),
                Nullifier::from_bytes(&bound.nullifier).unwrap(),
                bound.rk.try_into().unwrap(),
                ExtractedNoteCommitment::from_bytes(&bound.cmx).unwrap(),
                spends,
                outputs,
            );
            Proof::new(bound.zkproof.clone())
                .verify(&theirs, &[instance])
                .is_ok()
        };
        let we_accept = |bound: &ValueBound| {
            let cv = ValueCommitment::from_bytes(&bound.cv).unwrap();
            bound.verify_action(&ours, &cv).is_some()
        };

        assert!(we_accept(&bound) && orchard_accepts(&bound, false, true));
        assert!(!orchard_accepts(&bound, true, true));
        assert!(!orchard_accepts(&bound, false, false));

        let mut altered = bound.clone();
        altered.nullifier = bound.cmx;
        assert!(!we_accept(&altered) && !orchard_accepts(&altered, false, true));
        altered = bound.clone();
        altered.zkproof[2000] ^= 1;
        assert!(!we_accept(&altered) && !orchard_accepts(&altered, false, true));
    }
}
