import initWasm, * as wasm from "../wasm/zql.js";
import type { InitInput } from "../wasm/zql.js";

export interface Position {
  /** One-based. */
  line: number;
  /** One-based, in UTF-16 code units. */
  column: number;
}

export interface Diagnostic {
  /** Stable code such as `ZQL503`. */
  code: string;
  message: string;
  help?: string;
  /** Byte range in the UTF-8 source. */
  span: { start: number; end: number };
  start: Position;
  end: Position;
}

export type Plan = "orchard-unspent-note-exists" | "orchard-unspent-note-with-min-value";

export type CompileResult =
  | { ok: true; plan: Plan; canonical: string; diagnostics: [] }
  | { ok: false; plan: null; canonical: null; diagnostics: Diagnostic[] };

export type Network = "mainnet" | "testnet";

/** Public commitment to the Orchard pool at one block. Byte strings are hex. */
export interface Snapshot {
  network: Network;
  height: number;
  block_hash: string;
  block_time: number;
  orchard: {
    note_commitment_root: string;
    nullifier_gap_root: string;
    nullifier_count: number;
    nullifier_set_hash: string;
  };
}

/** Public facts established by a valid proof. */
export interface Claim {
  query: string;
  /** The note holds at least this many zatoshis, if the query asks for that. */
  min_value: number | null;
  snapshot: Snapshot;
  challenge: string | null;
  statement_digest: string;
  /** Same note and same statement give the same nullifier. */
  nullifier: string;
}

export type VerifyResult =
  | { status: "valid"; claim: Claim }
  /** The proof was not judged, because its snapshot is not trusted. */
  | { status: "untrusted-snapshot"; snapshot: Snapshot; message: string }
  | { status: "invalid"; message: string };

/** Fields of a lightwalletd `TreeState` for the snapshot's block. */
export interface TreeState {
  hash: string;
  time: number;
  orchardTree: string;
}

export interface VerifyOptions {
  /**
   * Snapshots to accept instead of the pinned ones. You vouch for them: a proof
   * against made-up roots says nothing about Zcash.
   */
  trustedSnapshots?: Snapshot[];
  /** The challenge you gave the prover. Verification fails if it differs. */
  challenge?: string;
}

/** A loaded ZQL compiler and verifier. Everything runs in this process. */
export class Zql {
  #verifier: wasm.Verifier | undefined;

  private constructor() {}

  /**
   * Load the WebAssembly module.
   *
   * @param source URL, `Response`, bytes or module for `@zql/sdk/zql.wasm`.
   *   Defaults to the file next to this package, which works with bundlers that
   *   support `new URL(..., import.meta.url)`. In Node.js use `@zql/sdk/node`.
   */
  static async load(source?: InitInput | Promise<InitInput>): Promise<Zql> {
    await initWasm(source === undefined ? undefined : { module_or_path: source });
    return new Zql();
  }

  get languageVersion(): string {
    return wasm.languageVersion();
  }

  /** Compile a query. Invalid queries are returned as diagnostics, not thrown. */
  compile(source: string): CompileResult {
    return JSON.parse(wasm.compile(source)) as CompileResult;
  }

  /** Snapshots this release trusts by default. */
  pinnedSnapshots(): Snapshot[] {
    return JSON.parse(wasm.pinnedSnapshots()) as Snapshot[];
  }

  /**
   * Check a snapshot's block hash, time, note commitment root and nullifier
   * count against chain data. The root is recomputed from the tree. Returns the
   * reason they differ, or `undefined` if they match.
   *
   * The nullifier gap root is not a consensus value and is not covered. To check
   * it, rebuild the snapshot with `zql snapshot build`.
   */
  checkSnapshot(snapshot: Snapshot, state: TreeState): string | undefined {
    return wasm.checkSnapshot(
      JSON.stringify(snapshot),
      state.hash,
      state.time,
      state.orchardTree,
    );
  }

  /**
   * Verify a proof file. The first call also derives the Halo 2 parameters.
   *
   * This blocks the calling thread for a moment, so use a worker in a UI.
   */
  verify(artifact: string, options: VerifyOptions = {}): VerifyResult {
    this.#verifier ??= new wasm.Verifier();
    const trusted = options.trustedSnapshots;
    const outcome = this.#verifier.verify(
      artifact,
      trusted && JSON.stringify(trusted),
      options.challenge,
    );
    return JSON.parse(outcome) as VerifyResult;
  }
}
