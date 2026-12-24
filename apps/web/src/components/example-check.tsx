"use client";

import { useState } from "react";

import { fetchExampleProof, useVerification } from "@/lib/use-verification";
import styles from "./example-check.module.css";
import { Verdict } from "./verdict";

type Variant = "original" | "altered";

/** Flip the lowest bit of the statement nullifier. */
function alter(artifact: string): string {
  const parsed = JSON.parse(artifact) as { proof: { nullifier: string } };
  const { nullifier } = parsed.proof;
  const first = (Number.parseInt(nullifier.slice(0, 2), 16) ^ 1).toString(16).padStart(2, "0");
  parsed.proof.nullifier = first + nullifier.slice(2);
  return JSON.stringify(parsed);
}

/** Verifies the example proof, or a copy with one bit changed, in the page. */
export function ExampleCheck() {
  const { state, verify } = useVerification();
  const [variant, setVariant] = useState<Variant>();
  const [problem, setProblem] = useState<string>();

  const run = async (next: Variant) => {
    setVariant(next);
    setProblem(undefined);
    try {
      const artifact = await fetchExampleProof();
      await verify(next === "altered" ? alter(artifact) : artifact);
    } catch (error) {
      setProblem(error instanceof Error ? error.message : String(error));
    }
  };
  const running = state.phase === "running";

  return (
    <div className={styles.check}>
      <div className={styles.actions}>
        <button
          className="button"
          type="button"
          aria-pressed={variant === "original"}
          disabled={running}
          onClick={() => run("original")}
        >
          Verify the proof
        </button>
        <button
          className="button quiet"
          type="button"
          aria-pressed={variant === "altered"}
          disabled={running}
          onClick={() => run("altered")}
        >
          Change one bit and verify
        </button>
      </div>
      <div className={styles.result}>
        {problem ? <p>{problem}</p> : <Verdict state={state} />}
        {state.phase === "idle" && !problem && (
          <p className={styles.idle}>The result appears here.</p>
        )}
      </div>
    </div>
  );
}
