"use client";

import { useRef, useState } from "react";

import { fetchExampleProof, useVerification } from "@/lib/use-verification";
import styles from "./proof-checker.module.css";
import { Verdict } from "./verdict";

/** Import a proof file and verify it. The file never leaves the browser. */
export function ProofChecker() {
  const { state, verify, reset } = useVerification();
  const [artifact, setArtifact] = useState("");
  const [name, setName] = useState<string>();
  const [challenge, setChallenge] = useState("");
  const [problem, setProblem] = useState<string>();
  const [dragging, setDragging] = useState(false);
  const input = useRef<HTMLInputElement>(null);

  const load = (label: string, text: string) => {
    setName(label);
    setArtifact(text);
    setProblem(undefined);
    reset();
  };
  const loadFile = async (file: File | undefined) => {
    if (file) load(file.name, await file.text());
  };
  const loadExample = async () => {
    try {
      load("example-proof.json", await fetchExampleProof());
    } catch (error) {
      setProblem(error instanceof Error ? error.message : String(error));
    }
  };

  return (
    <div className={styles.checker}>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void verify(artifact, challenge ? { challenge } : undefined);
        }}
      >
        <div
          className={styles.drop}
          data-dragging={dragging}
          onDragOver={(event) => {
            event.preventDefault();
            setDragging(true);
          }}
          onDragLeave={() => setDragging(false)}
          onDrop={(event) => {
            event.preventDefault();
            setDragging(false);
            void loadFile(event.dataTransfer.files[0]);
          }}
        >
          <p>{name ?? "Drop a proof file here"}</p>
          <div>
            <button className="button quiet" type="button" onClick={() => input.current?.click()}>
              Choose file
            </button>
            <button className="button quiet" type="button" onClick={loadExample}>
              Load example
            </button>
          </div>
          <input
            ref={input}
            type="file"
            accept=".json,application/json"
            aria-label="Proof file"
            hidden
            onChange={(event) => {
              void loadFile(event.target.files?.[0]);
              event.target.value = "";
            }}
          />
        </div>

        <label className={styles.field}>
          <span>Expected challenge, if you gave the prover one</span>
          <input
            value={challenge}
            autoComplete="off"
            spellCheck={false}
            onChange={(event) => {
              setChallenge(event.target.value);
              reset();
            }}
          />
        </label>
        <button className="button" disabled={!artifact || state.phase === "running"}>
          {state.phase === "running" ? "Verifying" : "Verify proof"}
        </button>
        {problem && <p className={styles.problem}>{problem}</p>}
      </form>
      <Verdict state={state} />
    </div>
  );
}
