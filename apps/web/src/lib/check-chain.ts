import type { Snapshot, TreeState } from "@zql/sdk";

import { compiler } from "./zql-client";

export type ChainCheck = { server: string; mismatch?: string };

/**
 * Compare a pinned snapshot with a live node. The API only relays the node's raw
 * answer; the commitment root is recomputed here.
 */
export async function checkChain(snapshot: Snapshot): Promise<ChainCheck> {
  const { network, height } = snapshot;
  const response = await fetch(`/api/tree-state?network=${network}&height=${height}`);
  const body = (await response.json()) as { error?: string; server: string; state: TreeState };
  if (!response.ok) throw new Error(body.error ?? "The chain check failed");
  const mismatch = await compiler.call("checkSnapshot", snapshot, body.state);
  return { server: body.server, mismatch };
}
