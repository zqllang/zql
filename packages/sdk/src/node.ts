import { execFile } from "node:child_process";
import { readFile } from "node:fs/promises";
import { promisify } from "node:util";

import { Zql } from "./index.js";

export * from "./index.js";

/** Load the compiler and verifier in Node.js. */
export async function loadZql(): Promise<Zql> {
  return Zql.load(await readFile(new URL("../wasm/zql_bg.wasm", import.meta.url)));
}

export interface ProveOptions {
  /** File containing the query. */
  queryFile: string;
  /** Directory written by `zql snapshot build`. */
  snapshotDir: string;
  /** File with a BIP 39 phrase or hex seed. Read by the CLI, never by this process. */
  seedFile: string;
  /** Height of the wallet's first transaction. */
  birthday: number;
  /** Where to write the proof. */
  out: string;
  account?: number;
  challenge?: string;
  lightwalletd?: string;
  /** Path to the `zql` executable. Defaults to `zql` on `PATH`. */
  zqlPath?: string;
}

/**
 * Generate a proof with the local `zql` executable and return the artifact.
 *
 * Proving is native only: it needs the wallet seed and the full nullifier set.
 */
export async function prove(options: ProveOptions): Promise<string> {
  const flags: Record<string, string | number | undefined> = {
    snapshot: options.snapshotDir,
    "seed-file": options.seedFile,
    birthday: options.birthday,
    out: options.out,
    account: options.account,
    challenge: options.challenge,
    lightwalletd: options.lightwalletd,
  };
  const args = ["prove"];
  for (const [name, value] of Object.entries(flags)) {
    if (value !== undefined) args.push(`--${name}=${value}`);
  }
  args.push("--", options.queryFile);
  await promisify(execFile)(options.zqlPath ?? "zql", args);
  return readFile(options.out, "utf8");
}
