use std::future::Future;
use std::ops::RangeInclusive;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use blake2b_simd::Params;
use http::Uri;
use thiserror::Error;
use zair_core::base::{NULLIFIER_SIZE, Nullifier, SanitiseNullifiers};
use zair_nonmembership::OrchardGapTree;
use zair_scan::light_walletd::LightWalletd;
use zair_scan::light_walletd::error::LightWalletdError;
use zair_scan::scanner::ScanVisitor;
use zair_sdk::common::{MAINNET_LIGHTWALLETD_URL, TESTNET_LIGHTWALLETD_URL};
use zair_sdk::network_params::{ORCHARD_MAINNET_START, ORCHARD_TESTNET_START};
use zql_proof::{ChainError, ChainState, Network, OrchardSnapshot, Snapshot};

/// Blocks fetched per request. Small enough that a retry is cheap.
const CHUNK_BLOCKS: u64 = 20_000;
const MAX_ATTEMPTS: u32 = 5;

/// Reconnect when a server sends no block for this long.
const STALL_LIMIT: Duration = Duration::from_secs(20);

#[derive(Debug, Error)]
pub enum SnapshotError {
    #[error("Orchard activates on {network} at height {activation}; {height} is too early")]
    BeforeOrchard {
        network: Network,
        activation: u64,
        height: u64,
    },
    #[error("invalid lightwalletd URL: {0}")]
    Url(#[from] http::uri::InvalidUri),
    #[error("lightwalletd: {0}")]
    Lightwalletd(#[from] LightWalletdError),
    #[error(transparent)]
    Chain(#[from] ChainError),
    #[error("lightwalletd stopped sending blocks for heights {start}..={end}")]
    Stalled { start: u64, end: u64 },
    #[error("lightwalletd returned {found} of {expected} blocks for heights {start}..={end}")]
    MissingBlocks {
        start: u64,
        end: u64,
        expected: u64,
        found: u64,
    },
    #[error(
        "incomplete nullifier set: collected {nullifiers}, but the Orchard tree has {commitments} \
         commitments and every action adds one of each"
    )]
    Incomplete { nullifiers: u64, commitments: u64 },
    #[error("cannot build the nullifier gap tree: {0}")]
    GapTree(String),
    #[error("nullifier file is not a sorted list of {NULLIFIER_SIZE}-byte entries")]
    MalformedNullifiers,
    #[error("{0} does not match the snapshot")]
    Mismatch(&'static str),
    #[error("worker task failed: {0}")]
    Worker(#[from] tokio::task::JoinError),
}

/// Orchard nullifiers in ascending order, without duplicates.
pub struct NullifierSet(SanitiseNullifiers);

impl NullifierSet {
    /// Read the on-disk form: 32-byte entries, strictly ascending.
    ///
    /// # Errors
    /// Fails if the length is wrong or the entries are out of order.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, SnapshotError> {
        if bytes.len() % NULLIFIER_SIZE != 0 {
            return Err(SnapshotError::MalformedNullifiers);
        }
        let entries = bytes.chunks_exact(NULLIFIER_SIZE).map(|chunk| {
            let mut entry = [0; NULLIFIER_SIZE];
            entry.copy_from_slice(chunk);
            Nullifier::new(entry)
        });
        let set = Self(SanitiseNullifiers::new(entries.collect()));
        // Sorting must have been a no-op, or the file is not canonical.
        if set.to_bytes() != bytes {
            return Err(SnapshotError::MalformedNullifiers);
        }
        Ok(set)
    }

    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        self.0
            .iter()
            .flat_map(|nullifier| <[u8; 32]>::from(*nullifier))
            .collect()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn hash(&self) -> [u8; 32] {
        let hash = Params::new().hash_length(32).hash(&self.to_bytes());
        let mut out = [0; 32];
        out.copy_from_slice(hash.as_bytes());
        out
    }

    fn gap_tree(&self) -> Result<OrchardGapTree, SnapshotError> {
        OrchardGapTree::from_nullifiers_with_progress(&self.0, |_, _| {})
            .map_err(|error| SnapshotError::GapTree(error.to_string()))
    }

    /// Recompute the gap tree and check that this is the set `snapshot` commits to.
    ///
    /// # Errors
    /// Fails if the count, hash or root differs.
    pub fn check(&self, snapshot: &Snapshot) -> Result<(), SnapshotError> {
        self.check_hash(snapshot)?;
        if self.gap_tree()?.root_bytes() != snapshot.orchard.nullifier_gap_root {
            return Err(SnapshotError::Mismatch("nullifier gap root"));
        }
        Ok(())
    }

    /// The cheap part of [`check`](Self::check), for callers that rebuild the
    /// tree themselves.
    pub(crate) fn check_hash(&self, snapshot: &Snapshot) -> Result<(), SnapshotError> {
        if self.len() as u64 != snapshot.orchard.nullifier_count {
            return Err(SnapshotError::Mismatch("nullifier count"));
        }
        if self.hash() != snapshot.orchard.nullifier_set_hash {
            return Err(SnapshotError::Mismatch("nullifier set hash"));
        }
        Ok(())
    }
}

pub struct BuiltSnapshot {
    pub snapshot: Snapshot,
    pub nullifiers: NullifierSet,
    pub gap_tree: OrchardGapTree,
}

/// Public lightwalletd server used when none is given.
#[must_use]
pub const fn default_lightwalletd(network: Network) -> &'static str {
    match network {
        Network::Mainnet => MAINNET_LIGHTWALLETD_URL,
        Network::Testnet => TESTNET_LIGHTWALLETD_URL,
    }
}

const fn orchard_activation(network: Network) -> u64 {
    match network {
        Network::Mainnet => ORCHARD_MAINNET_START,
        Network::Testnet => ORCHARD_TESTNET_START,
    }
}

/// Collect every Orchard nullifier up to `height` and commit to the set.
///
/// `progress` receives the number of blocks read and the total.
///
/// # Errors
/// Fails if the server cannot be read, or if the number of nullifiers differs
/// from the size of the Orchard commitment tree at `height`.
pub async fn build_snapshot(
    network: Network,
    height: u64,
    lightwalletd: &str,
    streams: usize,
    progress: impl Fn(u64, u64) + Send + Sync + 'static,
) -> Result<BuiltSnapshot, SnapshotError> {
    let activation = orchard_activation(network);
    if height < activation {
        return Err(SnapshotError::BeforeOrchard {
            network,
            activation,
            height,
        });
    }
    let state = fetch_chain_state(lightwalletd, height).await?;
    let nullifiers =
        collect_nullifiers(activation..=height, lightwalletd, streams, progress).await?;
    if nullifiers.len() as u64 != state.commitments {
        return Err(SnapshotError::Incomplete {
            nullifiers: nullifiers.len() as u64,
            commitments: state.commitments,
        });
    }

    let (nullifiers, gap_tree) = tokio::task::spawn_blocking(move || {
        let tree = nullifiers.gap_tree()?;
        Ok::<_, SnapshotError>((nullifiers, tree))
    })
    .await??;

    Ok(BuiltSnapshot {
        snapshot: Snapshot {
            network,
            height,
            block_hash: state.block_hash,
            block_time: state.block_time,
            orchard: OrchardSnapshot {
                note_commitment_root: state.note_commitment_root,
                nullifier_gap_root: gap_tree.root_bytes(),
                nullifier_count: nullifiers.len() as u64,
                nullifier_set_hash: nullifiers.hash(),
            },
        },
        nullifiers,
        gap_tree,
    })
}

/// Check the consensus values of a snapshot against a lightwalletd server.
///
/// This covers the block hash, time, note commitment root and nullifier count.
/// The gap root needs the nullifier set: see [`NullifierSet::check`].
///
/// # Errors
/// Fails if the server cannot be read or any value differs.
pub async fn check_against_chain(
    snapshot: &Snapshot,
    lightwalletd: &str,
) -> Result<(), SnapshotError> {
    let state = fetch_chain_state(lightwalletd, snapshot.height).await?;
    Ok(state.check(snapshot)?)
}

async fn fetch_chain_state(lightwalletd: &str, height: u64) -> Result<ChainState, SnapshotError> {
    let client = LightWalletd::connect(lightwalletd.parse()?).await?;
    let state = client.get_tree_state(height).await?;
    Ok(ChainState::parse(
        &state.hash,
        state.time.into(),
        &state.orchard_tree,
    )?)
}

#[derive(Default)]
struct OrchardNullifiers(Vec<Nullifier>);

impl ScanVisitor for OrchardNullifiers {
    fn on_orchard_nullifier(&mut self, nullifier: &[u8; 32]) {
        self.0.push(Nullifier::new(*nullifier));
    }
}

async fn collect_nullifiers(
    range: RangeInclusive<u64>,
    lightwalletd: &str,
    streams: usize,
    progress: impl Fn(u64, u64) + Send + Sync + 'static,
) -> Result<NullifierSet, SnapshotError> {
    let (first, last) = (*range.start(), *range.end());
    let total = last - first + 1;
    let next_start = Arc::new(AtomicU64::new(first));
    let blocks_read = Arc::new(AtomicU64::new(0));
    let progress = Arc::new(progress);

    let mut workers = tokio::task::JoinSet::new();
    for _ in 0..streams.max(1) {
        let url: Uri = lightwalletd.parse()?;
        let next_start = Arc::clone(&next_start);
        let blocks_read = Arc::clone(&blocks_read);
        let progress = Arc::clone(&progress);
        workers.spawn(async move {
            let mut collected = Vec::new();
            loop {
                let start = next_start.fetch_add(CHUNK_BLOCKS, Ordering::Relaxed);
                if start > last {
                    return Ok::<_, SnapshotError>(collected);
                }
                let end = last.min(start + CHUNK_BLOCKS - 1);
                collected.extend(fetch_chunk(&url, start..=end).await?);
                let count = end - start + 1;
                progress(
                    blocks_read.fetch_add(count, Ordering::Relaxed) + count,
                    total,
                );
            }
        });
    }

    let mut all = Vec::new();
    // Dropping the set on error aborts the remaining workers.
    while let Some(result) = workers.join_next().await {
        all.extend(result??);
    }
    Ok(NullifierSet(SanitiseNullifiers::new(all)))
}

/// Read one chunk, retrying from scratch on a new connection if the stream
/// fails, stalls or ends early.
///
/// ZAIR treats an early end of stream as success, so the block count is
/// checked here.
async fn fetch_chunk(
    url: &Uri,
    range: RangeInclusive<u64>,
) -> Result<Vec<Nullifier>, SnapshotError> {
    let (start, end) = (*range.start(), *range.end());
    let expected = end - start + 1;
    let mut attempt = 1;
    loop {
        let mut visitor = OrchardNullifiers::default();
        let found = AtomicU64::new(0);
        let scan = async {
            let client = LightWalletd::connect(url.clone()).await?;
            client
                .scan_nullifiers_with_progress(&mut visitor, &range, |_, _, _| {
                    found.fetch_add(1, Ordering::Relaxed);
                })
                .await
        };
        let result = unless_stalled(scan, &found).await;
        let found = found.into_inner();
        let error = match result {
            Some(Ok(())) if found == expected => return Ok(visitor.0),
            Some(Ok(())) => SnapshotError::MissingBlocks {
                start,
                end,
                expected,
                found,
            },
            Some(Err(error)) => error.into(),
            None => SnapshotError::Stalled { start, end },
        };
        if attempt == MAX_ATTEMPTS {
            return Err(error);
        }
        tokio::time::sleep(Duration::from_secs(1 << attempt)).await;
        attempt += 1;
    }
}

/// Run `work`, giving up if `progress` does not change for [`STALL_LIMIT`].
async fn unless_stalled<T>(work: impl Future<Output = T>, progress: &AtomicU64) -> Option<T> {
    let mut work = pin!(work);
    let mut before = progress.load(Ordering::Relaxed);
    loop {
        if let Ok(output) = tokio::time::timeout(STALL_LIMIT, &mut work).await {
            return Some(output);
        }
        let now = progress.load(Ordering::Relaxed);
        if now == before {
            return None;
        }
        before = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn only_silent_streams_count_as_stalled() {
        let blocks = AtomicU64::new(0);
        let slow = async {
            for _ in 0..10 {
                tokio::time::sleep(STALL_LIMIT / 2).await;
                blocks.fetch_add(1, Ordering::Relaxed);
            }
        };
        assert_eq!(unless_stalled(slow, &blocks).await, Some(()));
        assert_eq!(
            unless_stalled(std::future::pending::<()>(), &blocks).await,
            None
        );
    }

    fn set(entries: &[u8]) -> Vec<u8> {
        entries
            .iter()
            .flat_map(|low| {
                let mut bytes = [0; 32];
                bytes[0] = *low;
                bytes
            })
            .collect()
    }

    #[test]
    fn nullifier_files_must_be_canonical() {
        assert_eq!(NullifierSet::from_bytes(&set(&[1, 2, 9])).unwrap().len(), 3);
        assert!(NullifierSet::from_bytes(&[]).unwrap().is_empty());
        for bad in [set(&[2, 1]), set(&[1, 1]), vec![0; 33]] {
            assert!(matches!(
                NullifierSet::from_bytes(&bad),
                Err(SnapshotError::MalformedNullifiers)
            ));
        }
    }

    #[test]
    fn a_changed_nullifier_set_is_detected() {
        let nullifiers = NullifierSet::from_bytes(&set(&[1, 2, 9])).unwrap();
        let mut snapshot = Snapshot {
            network: Network::Testnet,
            height: 1,
            block_hash: [0; 32],
            block_time: 0,
            orchard: OrchardSnapshot {
                note_commitment_root: [0; 32],
                nullifier_gap_root: nullifiers.gap_tree().unwrap().root_bytes(),
                nullifier_count: 3,
                nullifier_set_hash: nullifiers.hash(),
            },
        };
        nullifiers.check(&snapshot).unwrap();
        // Dropping a spent nullifier would make a spent note look unspent.
        let shorter = NullifierSet::from_bytes(&set(&[1, 9])).unwrap();
        assert!(shorter.check(&snapshot).is_err());
        let replaced = NullifierSet::from_bytes(&set(&[1, 3, 9])).unwrap();
        assert!(replaced.check(&snapshot).is_err());
        snapshot.orchard.nullifier_gap_root[0] ^= 1;
        assert!(nullifiers.check(&snapshot).is_err());
    }
}
