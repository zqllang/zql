use orchard::Anchor;
use orchard::builder::{Builder, BundleType};
use orchard::circuit::ProvingKey;
use orchard::keys::{FullViewingKey, Scope, SpendingKey};
use orchard::primitives::redpallas::{Binding, SigningKey};
use orchard::value::{NoteValue, ValueCommitTrapdoor};
use rand::RngCore as _;
use rand::rngs::OsRng;
use zql_proof::ValueBound;

/// The value commitment of a claim proof, opened.
pub struct OpenedValue {
    pub value: u64,
    pub cv: [u8; 32],
    /// Commitment randomness. Reveals the value to anyone who knows it.
    pub rcv: [u8; 32],
}

/// Prove that a note is worth at least `min`. See [`ValueBound`] for how.
///
/// Returns `None` if the note is worth less.
pub fn prove_value_bound(
    note: &OpenedValue,
    min: u64,
    message_hash: &[u8; 32],
) -> Option<ValueBound> {
    balance(note, note.value.checked_sub(min)?, message_hash)
}

/// Commit to `rest` and sign with the blinding of both commitments. Verifies
/// only if the note's value is exactly `rest` plus the bound.
fn balance(note: &OpenedValue, rest: u64, message_hash: &[u8; 32]) -> Option<ValueBound> {
    let mut rng = OsRng;

    // A coinbase bundle has spends disabled and exactly one action per output.
    let mut builder = Builder::new(BundleType::Coinbase, Anchor::empty_tree());
    // The output note never reaches the chain, so nobody needs its key.
    let recipient = FullViewingKey::from(&random_key()).address_at(0u32, Scope::External);
    builder
        .add_output(None, recipient, NoteValue::from_raw(rest), [0; 512])
        .ok()?;
    let (mut bundle, _) = builder.build_for_pczt(&mut rng).ok()?;
    bundle.create_proof(&ProvingKey::build(), rng).ok()?;

    let [action] = bundle.actions().as_slice() else {
        return None;
    };
    let mut bound = ValueBound {
        zkproof: bundle.zkproof().as_ref()?.as_ref().to_vec(),
        cv: action.cv_net().to_bytes(),
        nullifier: action.spend().nullifier().to_bytes(),
        rk: action.spend().rk().into(),
        cmx: action.output().cmx().to_bytes(),
        binding_sig: [0; 64],
    };

    let note_rcv = Option::<ValueCommitTrapdoor>::from(ValueCommitTrapdoor::from_bytes(note.rcv))?;
    let binding_key = note_rcv + action.rcv().as_ref()?;
    let binding_key = SigningKey::<Binding>::try_from(binding_key.to_bytes()).ok()?;
    let message = bound.message(message_hash, &note.cv);
    bound.binding_sig = (&binding_key.sign(rng, &message)).into();
    Some(bound)
}

fn random_key() -> SpendingKey {
    loop {
        let mut bytes = [0; 32];
        OsRng.fill_bytes(&mut bytes);
        // Fails with negligible probability.
        if let Some(key) = SpendingKey::from_bytes(bytes).into_option() {
            return key;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::LazyLock;

    use orchard::value::ValueCommitment;
    use zql_lang::MAX_MONEY;
    use zql_proof::ActionKey;

    use super::*;

    static KEY: LazyLock<ActionKey> = LazyLock::new(ActionKey::build);
    const MESSAGE: [u8; 32] = [7; 32];

    /// A commitment like the one a claim proof exposes.
    fn note(value: u64) -> OpenedValue {
        let mut rcv = [0; 32];
        OsRng.fill_bytes(&mut rcv[..31]);
        let trapdoor = ValueCommitTrapdoor::from_bytes(rcv).unwrap();
        let value_sum = NoteValue::from_raw(value) - NoteValue::from_raw(0);
        OpenedValue {
            value,
            cv: ValueCommitment::derive(value_sum, trapdoor).to_bytes(),
            rcv,
        }
    }

    fn holds(bound: &ValueBound, note: &OpenedValue, min: u64) -> bool {
        bound.verify(&KEY, min, &note.cv, &MESSAGE).is_some()
    }

    #[test]
    fn accepts_values_at_and_above_the_bound() {
        for (value, min) in [(1, 1), (500, 100), (MAX_MONEY, 1), (MAX_MONEY, MAX_MONEY)] {
            let note = note(value);
            let bound = prove_value_bound(&note, min, &MESSAGE).unwrap();
            assert!(holds(&bound, &note, min), "{value} >= {min}");
            // The proof is for one exact bound.
            assert!(!holds(&bound, &note, min + 1), "{value} >= {}", min + 1);
        }
    }

    #[test]
    fn refuses_values_below_the_bound() {
        assert!(prove_value_bound(&note(99), 100, &MESSAGE).is_none());
        assert!(prove_value_bound(&note(0), 1, &MESSAGE).is_none());
    }

    /// A prover that skips the check above and lies about the difference.
    #[test]
    fn a_dishonest_prover_cannot_reach_the_bound() {
        let note = note(95);
        let min = 100_u64;
        // 95 - 100 wrapped to 64 bits, its magnitude, and no difference at all.
        for rest in [95_u64.wrapping_sub(min), min - 95, 0] {
            let bound = balance(&note, rest, &MESSAGE).unwrap();
            assert!(!holds(&bound, &note, min), "rest = {rest}");
        }
    }

    #[test]
    fn a_dishonest_prover_cannot_claim_a_larger_note() {
        // Correct for a note worth 200, presented with a note worth 95.
        let (small, large) = (note(95), note(200));
        let bound = prove_value_bound(&large, 100, &MESSAGE).unwrap();
        assert!(!holds(&bound, &small, 100));

        // Same, but signing with the small note's blinding.
        let forged = OpenedValue {
            value: 200,
            ..small
        };
        let bound = prove_value_bound(&forged, 100, &MESSAGE).unwrap();
        assert!(!holds(&bound, &forged, 100));
    }

    #[test]
    fn the_proof_is_bound_to_its_message() {
        let note = note(500);
        let bound = prove_value_bound(&note, 100, &MESSAGE).unwrap();
        assert!(bound.verify(&KEY, 100, &note.cv, &[8; 32]).is_none());
    }
}
