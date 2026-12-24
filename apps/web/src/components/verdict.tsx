import type { Claim, Network, Snapshot } from "@zql/sdk";

import type { Verification } from "@/lib/use-verification";
import styles from "./verdict.module.css";

export function formatTime(seconds: number): string {
  return `${new Date(seconds * 1000).toISOString().slice(0, 16).replace("T", " ")} UTC`;
}

/** Testnet coins are called TAZ and have no value. */
export function formatAmount(zatoshis: number, network: Network): string {
  const amount = (zatoshis / 1e8).toLocaleString("en-US", { maximumFractionDigits: 8 });
  return `${amount} ${network === "mainnet" ? "ZEC" : "TAZ"}`;
}

function Row({ name, children }: { name: string; children: React.ReactNode }) {
  return (
    <div>
      <dt>{name}</dt>
      <dd>{children}</dd>
    </div>
  );
}

export function SnapshotRows({ snapshot }: { snapshot: Snapshot }) {
  return (
    <>
      <Row name="Network">{snapshot.network}</Row>
      <Row name="Height">{snapshot.height.toLocaleString("en-US")}</Row>
      <Row name="Block time">{formatTime(snapshot.block_time)}</Row>
      <Row name="Block hash">
        <code>{snapshot.block_hash}</code>
      </Row>
    </>
  );
}

function ClaimRows({ claim }: { claim: Claim }) {
  return (
    <dl className={styles.rows}>
      <Row name="Query">
        <code>{claim.query}</code>
      </Row>
      {claim.min_value !== null && (
        <Row name="Minimum value">{formatAmount(claim.min_value, claim.snapshot.network)}</Row>
      )}
      <SnapshotRows snapshot={claim.snapshot} />
      <Row name="Challenge">
        {claim.challenge === null
          ? "None. Anyone who has this file can present it as their own."
          : claim.challenge}
      </Row>
      <Row name="Statement">
        <code>{claim.statement_digest}</code>
      </Row>
      <Row name="Nullifier">
        <code>{claim.nullifier}</code>
      </Row>
    </dl>
  );
}

/** Outcome of a verification. Says "valid" only for a proof that passed every check. */
export function Verdict({ state }: { state: Verification }) {
  if (state.phase === "idle") return null;
  if (state.phase === "running") {
    return (
      <div className={styles.verdict} role="status">
        <h3>
          Verifying <span className="caret" />
        </h3>
        <p>The first check derives the verifying key for this statement and can take 10 to 20 seconds.</p>
      </div>
    );
  }
  if (state.phase === "failed") {
    return (
      <div className={styles.verdict} data-tone="error" role="status">
        <h3>Could not verify</h3>
        <p>{state.message}</p>
      </div>
    );
  }
  const { result, seconds } = state;
  if (result.status === "valid") {
    const min = result.claim.min_value;
    return (
      <div className={styles.verdict} data-tone="valid" role="status">
        <h3>Valid proof</h3>
        <p>
          Checked in this browser in {seconds.toFixed(1)} s. The prover controls an Orchard note
          that was unspent at this block
          {min !== null && ` and holds at least ${formatAmount(min, result.claim.snapshot.network)}`}.
          The note, its exact value and its address are not in the file.
        </p>
        <ClaimRows claim={result.claim} />
      </div>
    );
  }
  if (result.status === "untrusted-snapshot") {
    return (
      <div className={styles.verdict} data-tone="error" role="status">
        <h3>Unknown snapshot</h3>
        <p>
          The proof was not checked. It refers to a snapshot this site does not pin, and a proof
          about unknown chain state means nothing. If you trust the snapshot, verify with{" "}
          <code>zql verify --snapshot</code>.
        </p>
        <dl className={styles.rows}>
          <SnapshotRows snapshot={result.snapshot} />
        </dl>
      </div>
    );
  }
  return (
    <div className={styles.verdict} data-tone="error" role="status">
      <h3>Not valid</h3>
      <p>{result.message[0]?.toUpperCase() + result.message.slice(1)}.</p>
    </div>
  );
}
