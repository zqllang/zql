"use client";

import type { CompileResult, Snapshot } from "@zql/sdk";
import { type FormEvent, useCallback, useEffect, useRef, useState } from "react";

import { checkChain } from "@/lib/check-chain";
import { fetchExampleProof, runVerification, type Verification } from "@/lib/use-verification";
import { compiler } from "@/lib/zql-client";
import styles from "./playground.module.css";
import { formatAmount, formatTime } from "./verdict";
import { ZqlEditor } from "./zql-editor";

const INITIAL_QUERY = `-- Prove control of an unspent note worth at least 1 ZEC.
-- Amounts are in zatoshis: 1 ZEC is 100_000_000.
PROVE EXISTS note
FROM zcash.orchard
WHERE note.unspent = true
  AND note.value >= 100_000_000;
`;

const HELP = `check             compile the query in the editor
verify            verify the imported proof
snapshots         list the snapshots this build trusts
chain <height>    compare a snapshot with a live node
clear             clear this terminal

Proving needs your wallet seed, so it only runs in the local CLI: zql prove`;

type Tone = "input" | "output" | "good" | "bad";
type Line = { id: number; tone: Tone; text: string };
type Proof = { name: string; text: string };

const message = (error: unknown) => (error instanceof Error ? error.message : String(error));

export function Playground() {
  const [source, setSource] = useState(INITIAL_QUERY);
  const [compiled, setCompiled] = useState<CompileResult>();
  const [snapshots, setSnapshots] = useState<Snapshot[]>([]);
  const [proof, setProof] = useState<Proof>();
  const [busy, setBusy] = useState(false);
  const [lines, setLines] = useState<Line[]>([
    { id: 0, tone: "output", text: "Type help for commands." },
  ]);
  const nextLine = useRef(1);
  const fileInput = useRef<HTMLInputElement>(null);

  const print = useCallback((tone: Tone, text: string) => {
    setLines((previous) => [...previous, { id: nextLine.current++, tone, text }]);
  }, []);

  useEffect(() => {
    compiler
      .call("pinnedSnapshots")
      .then((list) => setSnapshots(list.toReversed()))
      .catch((error) => print("bad", message(error)));
  }, [print]);

  // Keep the editor's error markers current while typing.
  useEffect(() => {
    let stale = false;
    const timer = setTimeout(() => {
      compiler.call("compile", source).then(
        (result) => !stale && setCompiled(result),
        () => {},
      );
    }, 120);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [source]);

  const check = async () => {
    const result = await compiler.call("compile", source);
    setCompiled(result);
    if (result.ok) {
      print("good", `ok: ${result.canonical}\ncircuit: ${result.plan}`);
      return;
    }
    for (const { code, message, help, start } of result.diagnostics) {
      const location = `${start.line}:${start.column}`;
      print("bad", `error[${code}] ${location}: ${message}${help ? `\n  help: ${help}` : ""}`);
    }
  };

  const verify = async (target = proof) => {
    if (!target) return print("bad", "No proof imported. Use Import proof or Load example.");
    print("output", `Verifying ${target.name}`);
    report(await runVerification(target.text), print);
  };

  const chain = async (height: string | undefined) => {
    const snapshot = height
      ? snapshots.find((item) => String(item.height) === height.replace(/[,_]/g, ""))
      : snapshots[0];
    if (!snapshot) return print("bad", `No pinned snapshot at height ${height}. Try snapshots.`);
    print("output", `Reading ${snapshot.network} block ${snapshot.height}`);
    const { server, mismatch } = await checkChain(snapshot);
    if (mismatch) return print("bad", `${mismatch}, according to ${server}`);
    print(
      "good",
      `Matches ${server}: block hash, time, note commitment root and nullifier count.\n` +
        "The nullifier gap root is not a chain value. Rebuild the snapshot to check it.",
    );
  };

  const run = async (command: string) => {
    const [name = "", ...args] = command.trim().split(/\s+/);
    if (!name) return;
    print("input", command.trim());
    setBusy(true);
    try {
      if (name === "check") await check();
      else if (name === "verify") await verify();
      else if (name === "chain") await chain(args[0]);
      else if (name === "snapshots") {
        for (const { network, height, block_time } of snapshots) {
          print("output", `${network}  ${height}  ${formatTime(block_time)}`);
        }
      } else if (name === "help") print("output", HELP);
      else if (name === "prove") {
        print("output", "Proving runs on your machine only. See Docs, CLI.");
      } else if (name === "clear") setLines([]);
      else print("bad", `Unknown command: ${name}. Type help for commands.`);
    } catch (error) {
      print("bad", message(error));
    } finally {
      setBusy(false);
    }
  };

  const importProof = async (next: Promise<Proof>) => {
    try {
      const loaded = await next;
      setProof(loaded);
      print("output", `Imported ${loaded.name}. Nothing has been checked yet.`);
    } catch (error) {
      print("bad", message(error));
    }
  };

  const status = !compiled ? "Loading" : compiled.ok ? "Compiles" : `${compiled.diagnostics.length} error${compiled.diagnostics.length === 1 ? "" : "s"}`;

  return (
    <div className={styles.playground}>
      <section className={styles.editor} aria-label="Query">
        <div className={styles.bar}>
          <h2>query.zql</h2>
          <span data-ok={compiled?.ok} className={styles.status} role="status">
            {status}
          </span>
          <button className="button small" type="button" disabled={busy} onClick={() => run("check")}>
            Compile
          </button>
        </div>
        <div className={styles.monaco}>
          <ZqlEditor
            initialValue={INITIAL_QUERY}
            diagnostics={compiled?.diagnostics ?? []}
            onChange={setSource}
          />
        </div>
      </section>

      <Terminal lines={lines} busy={busy} onCommand={run} />

      <aside className={styles.side}>
        <section>
          <h2>Proof</h2>
          <p>{proof ? proof.name : "Import a proof file to verify it in this page."}</p>
          <div className={styles.actions}>
            <button
              className="button small"
              type="button"
              disabled={!proof || busy}
              onClick={() => run("verify")}
            >
              Verify
            </button>
            <button
              className="button quiet small"
              type="button"
              onClick={() => fileInput.current?.click()}
            >
              Import proof
            </button>
            <button
              className="button quiet small"
              type="button"
              onClick={() =>
                importProof(
                  fetchExampleProof().then((text) => ({ name: "example-proof.json", text })),
                )
              }
            >
              Load example
            </button>
          </div>
          <input
            ref={fileInput}
            type="file"
            accept=".json,application/json"
            aria-label="Proof file"
            hidden
            onChange={(event) => {
              const file = event.target.files?.[0];
              if (file) void importProof(file.text().then((text) => ({ name: file.name, text })));
              event.target.value = "";
            }}
          />
        </section>

        <section>
          <h2>Trusted snapshots</h2>
          {snapshots.map((snapshot) => (
            <SnapshotInfo
              key={snapshot.block_hash}
              snapshot={snapshot}
              busy={busy}
              onCheck={() => run(`chain ${snapshot.height}`)}
            />
          ))}
        </section>
      </aside>
    </div>
  );
}

function report(
  outcome: Extract<Verification, { phase: "done" | "failed" }>,
  print: (tone: Tone, text: string) => void,
) {
  if (outcome.phase === "failed") return print("bad", outcome.message);
  const { result, seconds } = outcome;
  if (result.status !== "valid") return print("bad", `NOT VALID: ${result.message}`);
  const { claim } = result;
  print(
    "good",
    [
      `VALID (${seconds.toFixed(1)} s)`,
      `query      ${claim.query}`,
      ...(claim.min_value === null
        ? []
        : [`minimum    ${formatAmount(claim.min_value, claim.snapshot.network)}`]),
      `network    ${claim.snapshot.network}`,
      `height     ${claim.snapshot.height}`,
      `challenge  ${claim.challenge === null ? "none" : JSON.stringify(claim.challenge)}`,
      `statement  ${claim.statement_digest}`,
      `nullifier  ${claim.nullifier}`,
    ].join("\n"),
  );
}

function SnapshotInfo({
  snapshot,
  busy,
  onCheck,
}: {
  snapshot: Snapshot;
  busy: boolean;
  onCheck: () => void;
}) {
  const { orchard } = snapshot;
  return (
    <div className={styles.snapshot}>
      <h3>
        {snapshot.network} {snapshot.height.toLocaleString("en-US")}
      </h3>
      <dl>
        <dt>Block time</dt>
        <dd>{formatTime(snapshot.block_time)}</dd>
        <dt>Spent notes</dt>
        <dd>{orchard.nullifier_count.toLocaleString("en-US")} nullifiers</dd>
        <dt>Note root</dt>
        <dd>
          <code title={orchard.note_commitment_root}>{orchard.note_commitment_root}</code>
        </dd>
        <dt>Gap root</dt>
        <dd>
          <code title={orchard.nullifier_gap_root}>{orchard.nullifier_gap_root}</code>
        </dd>
      </dl>
      <button className="button quiet small" type="button" disabled={busy} onClick={onCheck}>
        Check against chain
      </button>
    </div>
  );
}

function Terminal({
  lines,
  busy,
  onCommand,
}: {
  lines: Line[];
  busy: boolean;
  onCommand: (command: string) => void;
}) {
  const [command, setCommand] = useState("");
  const [history, setHistory] = useState<string[]>([]);
  const [cursor, setCursor] = useState(0);
  const log = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (log.current) log.current.scrollTop = log.current.scrollHeight;
  }, [lines, busy]);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (busy || !command.trim()) return;
    onCommand(command);
    setHistory([...history, command]);
    setCursor(history.length + 1);
    setCommand("");
  };
  const recall = (step: number) => {
    const next = Math.min(Math.max(cursor + step, 0), history.length);
    setCursor(next);
    setCommand(history[next] ?? "");
  };

  return (
    <section className={styles.terminal} aria-label="Terminal">
      <div ref={log} className={styles.log} role="log" tabIndex={0} data-native-scroll>
        {lines.map(({ id, tone, text }) => (
          <pre key={id} data-tone={tone}>
            {tone === "input" && <span>zql </span>}
            {text}
          </pre>
        ))}
        {busy && <span className="caret" />}
      </div>
      <form onSubmit={submit}>
        <label htmlFor="command">zql</label>
        <input
          id="command"
          value={command}
          autoComplete="off"
          autoCapitalize="off"
          spellCheck={false}
          onChange={(event) => setCommand(event.target.value)}
          onKeyDown={(event) => {
            if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
            event.preventDefault();
            recall(event.key === "ArrowUp" ? -1 : 1);
          }}
        />
      </form>
    </section>
  );
}
