import type { Metadata } from "next";
import Link from "next/link";

import { ProofChecker } from "@/components/proof-checker";
import styles from "./page.module.css";

export const metadata: Metadata = {
  title: "Verify a proof",
  description: "Check a ZQL proof file in your browser.",
};

export default function VerifyPage() {
  return (
    <div className={`wrap ${styles.page}`}>
      <div className={styles.intro}>
        <h1 className="enter">Verify a proof</h1>
        <p className="enter" style={{ "--i": 1 } as React.CSSProperties}>
          The verifier runs in this page as WebAssembly. Your file is not uploaded.
        </p>
        <p className="enter" style={{ "--i": 2 } as React.CSSProperties}>
          The example is a real proof about the Zcash testnet. It was made with a published test
          wallet, so it shows that the system works, not that a particular person owns coins.
        </p>
        <p className="enter" style={{ "--i": 3 } as React.CSSProperties}>
          <Link className="link" href="/docs/verification">
            What is checked
          </Link>
        </p>
      </div>
      <div className="enter" style={{ "--i": 2 } as React.CSSProperties}>
        <ProofChecker />
      </div>
    </div>
  );
}
