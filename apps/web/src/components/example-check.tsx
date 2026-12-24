"use client";

import { useState } from "react";

import { fetchExampleProof, useVerification } from "@/lib/use-verification";
import styles from "./example-check.module.css";
import { Verdict } from "./verdict";

type Variant = "original" | "altered";

/** Claim ten times the amount that was proven. */
const exaggerate = (artifact: string) => artifact.replace(">= 10000000;", ">= 100000000;");

/** Verifies the example proof, or a copy that claims a larger amount, in the page. */
export function ExampleCheck() {
  const { state, verify } = useVerification();
  const [variant, setVariant] = useState<Variant>();
  const [problem, setProblem] = useState<string>();

  const run = async (next: Variant) => {
    setVariant(next);
    setProblem(undefined);
    try {
      const artifact = await fetchExampleProof();
      await verify(next === "altered" ? exaggerate(artifact) : artifact);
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
          Verify: at least 0.1 TAZ
        </button>
        <button
          className="button quiet"
          type="button"
          aria-pressed={variant === "altered"}
          disabled={running}
          onClick={() => run("altered")}
        >
          Claim 1 TAZ instead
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
