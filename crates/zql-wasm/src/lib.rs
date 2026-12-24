//! JavaScript bindings. Values cross the boundary as JSON strings, which the
//! TypeScript SDK wraps in typed functions.

use serde::Serialize;
use wasm_bindgen::prelude::*;
use zql_lang::Report;
use zql_proof::{Artifact, ChainState, Claim, Snapshot, SnapshotTrust, VerifyError};

#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
}

/// Language version implemented by this build.
#[wasm_bindgen(js_name = languageVersion)]
#[must_use]
pub fn language_version() -> String {
    zql_lang::LANGUAGE_VERSION.to_owned()
}

/// Compile a query. Returns a JSON `Report`.
#[wasm_bindgen]
#[must_use]
pub fn compile(source: &str) -> String {
    json(&Report::compile(source))
}

/// Snapshots pinned in this build, as a JSON array.
#[wasm_bindgen(js_name = pinnedSnapshots)]
#[must_use]
pub fn pinned_snapshots() -> String {
    json(&zql_proof::pinned_snapshots())
}

/// Compare a snapshot with a lightwalletd `TreeState`. Returns the reason they
/// differ, or `undefined` if every consensus value matches.
///
/// # Errors
/// Throws if `snapshot` is malformed.
#[wasm_bindgen(js_name = checkSnapshot)]
pub fn check_snapshot(
    snapshot: &str,
    block_hash: &str,
    block_time: f64,
    orchard_tree: &str,
) -> Result<Option<String>, JsError> {
    let snapshot: Snapshot = serde_json::from_str(snapshot)?;
    let result = ChainState::parse(block_hash, block_time as u64, orchard_tree)
        .and_then(|state| state.check(&snapshot));
    Ok(result.err().map(|error| error.to_string()))
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "kebab-case")]
enum Outcome {
    Valid {
        claim: Box<Claim>,
    },
    /// The proof was not judged, because its snapshot is not trusted.
    UntrustedSnapshot {
        snapshot: Box<Snapshot>,
        message: String,
    },
    Invalid {
        message: String,
    },
}

/// Verifies proof artifacts. Construction derives the Halo 2 parameters, so
/// keep one instance.
#[wasm_bindgen]
#[derive(Default)]
pub struct Verifier(zql_proof::Verifier);

#[wasm_bindgen]
impl Verifier {
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Verify a proof file. `trusted_snapshots` is a JSON array, or `undefined`
    /// for the pinned set. Returns a JSON `Outcome`.
    ///
    /// # Errors
    /// Throws if `trusted_snapshots` is malformed. Every problem with the proof
    /// itself is reported in the outcome.
    pub fn verify(
        &self,
        artifact: &str,
        trusted_snapshots: Option<String>,
        challenge: Option<String>,
    ) -> Result<String, JsError> {
        let trust = match trusted_snapshots {
            Some(list) => SnapshotTrust::only(serde_json::from_str(&list)?),
            None => SnapshotTrust::pinned(),
        };
        Ok(json(&self.outcome(artifact, &trust, challenge.as_deref())))
    }

    fn outcome(&self, artifact: &str, trust: &SnapshotTrust, challenge: Option<&str>) -> Outcome {
        let artifact = match Artifact::from_json(artifact) {
            Ok(artifact) => artifact,
            Err(error) => {
                return Outcome::Invalid {
                    message: error.to_string(),
                };
            }
        };
        match self.0.verify(&artifact, trust, challenge) {
            Ok(claim) => Outcome::Valid {
                claim: Box::new(claim),
            },
            Err(error) => {
                let message = error.to_string();
                match error {
                    VerifyError::UntrustedSnapshot(snapshot) => {
                        Outcome::UntrustedSnapshot { snapshot, message }
                    }
                    _ => Outcome::Invalid { message },
                }
            }
        }
    }
}

fn json(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("bindings only serialize plain data")
}
