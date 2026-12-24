export const site = {
  name: "ZQL",
  tagline: "A query language for the shielded economy",
  description:
    "ZQL compiles SQL-like queries into zero-knowledge proofs about shielded Zcash notes.",
  repoUrl: "https://github.com/zqllang/zql",
  xUrl: "https://x.com/zqllang",
  contractAddress: "5ruKxZJe5hvs5REhyrkQKHE1ztEXHSAd6EyKiqBZpump",
} as const;

export const docs = [
  { href: "/docs", title: "Install" },
  { href: "/docs/language", title: "Language" },
  { href: "/docs/queries", title: "Supported queries" },
  { href: "/docs/snapshots", title: "Snapshots" },
  { href: "/docs/cli", title: "CLI" },
  { href: "/docs/sdk", title: "SDK" },
  { href: "/docs/verification", title: "Proof verification" },
  { href: "/docs/security", title: "Security and limits" },
] as const;
