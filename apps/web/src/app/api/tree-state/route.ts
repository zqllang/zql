import type { NextRequest } from "next/server";
import type { Snapshot } from "@zql/sdk";

import pinned from "../../../../../../snapshots/pinned.json";
import { fetchTreeState } from "@/lib/lightwalletd";

const snapshots = pinned as Snapshot[];

/**
 * Raw commitment tree state for a pinned snapshot's block. The browser
 * recomputes the root itself. Other heights are refused, so this is not an open
 * proxy.
 */
export async function GET(request: NextRequest): Promise<Response> {
  const { searchParams } = request.nextUrl;
  const snapshot = snapshots.find(
    ({ network, height }) =>
      network === searchParams.get("network") && String(height) === searchParams.get("height"),
  );
  if (!snapshot) return Response.json({ error: "No pinned snapshot here" }, { status: 404 });

  try {
    const result = await fetchTreeState(snapshot.network, snapshot.height);
    return Response.json(result, { headers: { "Cache-Control": "no-store" } });
  } catch {
    return Response.json({ error: "The lightwalletd server did not answer" }, { status: 502 });
  }
}
