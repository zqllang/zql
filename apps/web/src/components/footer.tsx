import Link from "next/link";

import { site } from "@/lib/site";
import { ContractAddress } from "./contract-address";

export function Footer() {
  return (
    <footer className="footer">
      <div className="wrap">
        <p>
          ZQL is an independent open-source project under the MIT license. It has not been audited.
          Proofs are made with{" "}
          <a className="link" href="https://github.com/equilibriumco/zair">
            ZAIR
          </a>{" "}
          by Equilibrium.
        </p>
        <ul>
          <li>
            <Link className="link" href="/docs">
              Docs
            </Link>
          </li>
          <li>
            <Link className="link" href="/docs/security">
              Security and limits
            </Link>
          </li>
          <li>
            <a className="link" href={site.repoUrl}>
              GitHub
            </a>
          </li>
          <li>
            <a className="link" href={site.xUrl}>
              X
            </a>
          </li>
        </ul>
        <ContractAddress />
      </div>
    </footer>
  );
}
