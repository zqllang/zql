"use client";

import type { CompileResult } from "@zql/sdk";
import { useEffect, useRef, useState } from "react";

import { compiler } from "@/lib/zql-client";
import { Zql } from "./code";
import styles from "./query-demo.module.css";

const EXAMPLES = [
  {
    name: "At least 1 ZEC",
    source:
      "PROVE EXISTS note\nFROM zcash.orchard\nWHERE note.unspent = true\n  AND note.value >= 100_000_000;",
  },
  {
    name: "Any unspent note",
    source: "PROVE EXISTS note\nFROM zcash.orchard\nWHERE note.unspent = true;",
  },
  {
    name: "Sapling pool",
    source: "PROVE EXISTS note\nFROM zcash.sapling\nWHERE note.unspent = true;",
  },
] as const;

const TYPING_MS = 26;

/** Small live editor. The output comes from the real compiler, running as WebAssembly. */
export function QueryDemo() {
  const [source, setSource] = useState<string>(EXAMPLES[0].source);
  const [result, setResult] = useState<CompileResult>();
  const [failure, setFailure] = useState<string>();
  const typing = useRef<ReturnType<typeof setInterval>>(undefined);

  const type = (text: string) => {
    clearInterval(typing.current);
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return setSource(text);
    let length = 0;
    setSource("");
    typing.current = setInterval(() => {
      length += 1;
      setSource(text.slice(0, length));
      if (length >= text.length) {
        clearInterval(typing.current);
        typing.current = undefined;
      }
    }, TYPING_MS);
  };

  useEffect(() => {
    type(EXAMPLES[0].source);
    return () => clearInterval(typing.current);
  }, []);

  // Compile once the text settles, so half-typed text does not flash errors.
  useEffect(() => {
    let stale = false;
    const timer = setTimeout(async () => {
      try {
        const compiled = await compiler.call("compile", source);
        if (!stale) setResult(compiled);
      } catch (error) {
        if (!stale) setFailure(error instanceof Error ? error.message : String(error));
      }
    }, 180);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [source]);

  return (
    <div className={`window ${styles.demo}`}>
      <div className={styles.examples} role="group" aria-label="Example queries">
        {EXAMPLES.map((example) => (
          <button
            key={example.name}
            type="button"
            aria-pressed={source === example.source}
            onClick={() => type(example.source)}
          >
            {example.name}
          </button>
        ))}
      </div>
      <div className={styles.editor}>
        <pre aria-hidden="true">
          <Zql>{source}</Zql>
          {"\n"}
        </pre>
        <textarea
          aria-label="ZQL query"
          value={source}
          rows={5}
          spellCheck={false}
          autoCapitalize="off"
          autoComplete="off"
          onChange={(event) => {
            clearInterval(typing.current);
            setSource(event.target.value);
          }}
        />
      </div>
      <div className={styles.output} aria-live="polite">
        <Output result={result} failure={failure} />
      </div>
    </div>
  );
}

function Output({ result, failure }: { result?: CompileResult; failure?: string }) {
  if (failure) return <p className={styles.error}>{failure}</p>;
  if (!result) return <p>Loading the compiler</p>;
  if (result.ok) {
    return (
      <p key="ok">
        <strong>Compiles.</strong> Circuit: <code>{result.plan}</code>
      </p>
    );
  }
  const [first] = result.diagnostics;
  if (!first) return null;
  return (
    <p key={first.code + first.message} className={styles.error}>
      <strong>
        {first.code} at {first.start.line}:{first.start.column}
      </strong>{" "}
      {first.message}
      {first.help && <span>{first.help}</span>}
    </p>
  );
}
