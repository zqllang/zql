"use client";

import type { VerifyOptions, VerifyResult } from "@zql/sdk";
import { useCallback, useState } from "react";

import { verifier } from "./zql-client";

export type Verification =
  | { phase: "idle" }
  | { phase: "running" }
  | { phase: "done"; result: VerifyResult; seconds: number }
  | { phase: "failed"; message: string };

/** Verify a proof file in the worker and measure how long it took. */
export async function runVerification(
  artifact: string,
  options?: VerifyOptions,
): Promise<Extract<Verification, { phase: "done" | "failed" }>> {
  const start = performance.now();
  try {
    const result = await verifier.call("verify", artifact, options);
    return { phase: "done", result, seconds: (performance.now() - start) / 1000 };
  } catch (error) {
    return { phase: "failed", message: error instanceof Error ? error.message : String(error) };
  }
}

export function useVerification() {
  const [state, setState] = useState<Verification>({ phase: "idle" });
  const verify = useCallback(async (artifact: string, options?: VerifyOptions) => {
    setState({ phase: "running" });
    setState(await runVerification(artifact, options));
  }, []);
  const reset = useCallback(() => setState({ phase: "idle" }), []);
  return { state, verify, reset };
}

/** A real proof made from a testnet note of a public test wallet. */
export async function fetchExampleProof(): Promise<string> {
  const response = await fetch("/example-proof.json");
  if (!response.ok) throw new Error("Could not load the example proof");
  return response.text();
}
