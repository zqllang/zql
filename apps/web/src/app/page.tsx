import Link from "next/link";
import type { CSSProperties } from "react";

import { Code, Zql } from "@/components/code";
import { ContractAddress } from "@/components/contract-address";
import { ExampleCheck } from "@/components/example-check";
import { Halftone } from "@/components/halftone";
import { QueryDemo } from "@/components/query-demo";
import styles from "./page.module.css";

const order = (index: number) => ({ "--i": index }) as CSSProperties;

const STEPS = [
  {
    name: "Compile",
    where: "Browser or CLI",
    text: "The compiler parses and type-checks the query, then picks a circuit. If no circuit can prove it, compilation fails.",
  },
  {
    name: "Snapshot",
    where: "CLI",
    text: "The CLI reads every Orchard action up to a block and commits to the full set of spent notes.",
  },
  {
    name: "Prove",
    where: "Your machine only",
    text: "Your keys find an unspent note. A Halo 2 proof ties it to the query and the snapshot.",
  },
  {
    name: "Verify",
    where: "Browser, CLI or SDK",
    text: "Anyone checks the proof file against a snapshot they trust. No keys and no server are needed.",
  },
];

const DISCLOSURE = [
  { item: "The query, with any minimum value", shown: true },
  { item: "Network, block and snapshot roots", shown: true },
  { item: "A nullifier for this statement only", shown: true },
  { item: "The challenge, if one was set", shown: true },
  { item: "Which note was used", shown: false },
  { item: "The note's exact value", shown: false },
  { item: "Your address and viewing keys", shown: false },
  { item: "The note's real Zcash nullifier", shown: false },
];

const OPTIONS = [
  {
    send: "A screenshot",
    learns: "Whatever is on the screen",
    faked: "Yes, in a minute",
  },
  {
    send: "A viewing key",
    learns: "Your balance and your payment history",
    faked: "It could be someone else's",
  },
  {
    send: "A ZQL proof",
    learns: "That you control a note of at least 5 ZEC",
    faked: "No, if the seller picks the text you sign",
  },
];

const SUPPORTED = `-- Any unspent note
PROVE EXISTS note
FROM zcash.orchard
WHERE note.unspent = true;

-- An unspent note of at least 5 ZEC
PROVE EXISTS note
FROM zcash.orchard
WHERE note.unspent = true
  AND note.value >= 500_000_000;`;

const REJECTED = [
  { code: "AND note.value <= 100", reason: "Only a minimum can be proven, not a maximum." },
  { code: "PROVE SUM note", reason: "No circuit adds up several notes. A proof covers one." },
  { code: "FROM zcash.sapling", reason: "The available circuit needs a trusted setup that has not been run." },
  { code: "FROM zcash.ironwood", reason: "The proof system does not read this pool yet." },
];

const COMMANDS = `zql snapshot build --network testnet --height 4300000 --out snap
zql prove query.zql --snapshot snap --birthday 4294400
zql verify proof.json`;

export default function HomePage() {
  return (
    <>
      <section className={styles.hero}>
        <div className={styles.intro}>
          <h1 className="enter">A query language for the shielded economy</h1>
          <p className="enter" style={order(1)}>
            Write a query about your shielded Zcash notes. ZQL compiles it to a zero-knowledge proof
            that anyone can check, without seeing the notes.
          </p>
          <div className={`enter ${styles.actions}`} style={order(2)}>
            <Link className="button" href="/playground">
              Open playground
            </Link>
            <Link className="button quiet" href="/docs">
              Read the docs
            </Link>
          </div>
          <div className={`enter ${styles.contract}`} style={order(3)}>
            <ContractAddress />
          </div>
        </div>
        <div className={`enter ${styles.stage}`} style={order(1)}>
          <Halftone className={styles.texture} />
          <QueryDemo />
        </div>
      </section>

      <section className={`wrap ${styles.section} ${styles.split}`}>
        <div className="reveal">
          <h2>Check a real proof</h2>
          <p className={styles.lead}>
            Someone proved that a Zcash testnet note holds at least 0.1 TAZ, the testnet coin. The
            exact amount is not in the file. Verify it here, then try to pass it off as ten times
            more.
          </p>
          <p className={styles.lead}>
            It was made with the ZQL command line and a published test wallet.{" "}
            <Link className="link" href="/verify">
              Verify your own file
            </Link>
          </p>
        </div>
        <div className="reveal" style={order(1)}>
          <ExampleCheck />
        </div>
      </section>

      <section className={`wrap ${styles.section}`}>
        <div className={`reveal ${styles.useCase}`}>
          <h2>Show you can pay without opening your wallet</h2>
          <p className={styles.lead}>
            You are buying something for 5 ZEC and the seller wants to know you have it. There are
            three ways to show them.
          </p>
        </div>
        <div className={`reveal ${styles.scroll}`} data-native-scroll tabIndex={0}>
          <table className={styles.options}>
            <thead>
              <tr>
                <th scope="col">You send</th>
                <th scope="col">The seller learns</th>
                <th scope="col">Can it be faked?</th>
              </tr>
            </thead>
            <tbody>
              {OPTIONS.map(({ send, learns, faked }) => (
                <tr key={send}>
                  <th scope="row">{send}</th>
                  <td data-label="The seller learns">{learns}</td>
                  <td data-label="Can it be faked?">{faked}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <p className={`reveal ${styles.lead}`}>
          The proof covers one Orchard note at one block. It does not lock the coins, so you could
          still spend them afterwards.
        </p>
      </section>

      <section className={`wrap ${styles.section}`}>
        <h2 className="reveal">From query to proof</h2>
        <ol className={styles.steps}>
          {STEPS.map(({ name, where, text }, index) => (
            <li key={name} className="reveal" style={order(index)}>
              <h3>{name}</h3>
              <p className={styles.where}>{where}</p>
              <p>{text}</p>
            </li>
          ))}
        </ol>
      </section>

      <section className={`wrap ${styles.section} ${styles.split}`}>
        <div className="reveal">
          <h2>What the verifier learns</h2>
          <p className={styles.lead}>
            A proof file is public. It says that its maker controls an Orchard note that was unspent
            at one block. If the query sets a minimum, it also says that the note holds at least that
            much.
          </p>
        </div>
        <table className={`reveal ${styles.disclosure}`} style={order(1)}>
          <thead>
            <tr>
              <th scope="col">Information</th>
              <th scope="col">In the proof file</th>
            </tr>
          </thead>
          <tbody>
            {DISCLOSURE.map(({ item, shown }) => (
              <tr key={item} data-shown={shown}>
                <th scope="row">{item}</th>
                <td>{shown ? "Public" : "Hidden"}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>

      <section className={`wrap ${styles.section}`}>
        <div className={`reveal ${styles.supported}`}>
          <div>
            <h2>What you can prove today</h2>
            <p className={styles.lead}>
              Two kinds of query. The compiler knows more of the language than it can prove, and
              anything without a circuit is an error that says why.
            </p>
          </div>
          <pre>
            <Zql>{SUPPORTED}</Zql>
          </pre>
        </div>
        <ul className={styles.rejected}>
          {REJECTED.map(({ code, reason }, index) => (
            <li key={code} className="reveal" style={order(index)}>
              <code>
                <Zql>{code}</Zql>
              </code>
              <span>{reason}</span>
            </li>
          ))}
        </ul>
      </section>

      <section className={`wrap ${styles.section} ${styles.split}`}>
        <div className="reveal">
          <h2>Prove on your own machine</h2>
          <p className={styles.lead}>
            Seed phrases go into the CLI and nowhere else. This site never asks for one. You need a
            wallet that already holds an Orchard note.
          </p>
          <div className={styles.actions}>
            <Link className="button" href="/docs">
              Install the CLI
            </Link>
            <Link className="button quiet" href="/docs/security">
              Security and limits
            </Link>
          </div>
        </div>
        <div className="reveal" style={order(1)}>
          <Code>{COMMANDS}</Code>
        </div>
      </section>
    </>
  );
}
