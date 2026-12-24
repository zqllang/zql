"use client";

import { useState } from "react";

import { site } from "@/lib/site";

export function ContractAddress() {
  const [label, setLabel] = useState("Copy");

  async function copy() {
    try {
      await navigator.clipboard.writeText(site.contractAddress);
      setLabel("Copied");
    } catch {
      setLabel("Copy failed");
    }
    setTimeout(() => setLabel("Copy"), 2000);
  }

  return (
    <div className="contract">
      <span>
        CA: <code>{site.contractAddress}</code>
      </span>
      <button className="button quiet small" type="button" onClick={copy}>
        <span aria-live="polite">{label}</span>
        <span className="visually-hidden"> contract address</span>
      </button>
    </div>
  );
}
