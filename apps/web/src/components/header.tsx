"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";

import { site } from "@/lib/site";
import { GitHubMark, Mark, XMark } from "./logo";

const links = [
  { href: "/playground", title: "Playground" },
  { href: "/verify", title: "Verify" },
  { href: "/docs", title: "Docs" },
];

export function Header() {
  const pathname = usePathname();
  return (
    <header className="header">
      <div className="wrap">
        <Link className="brand" href="/" aria-label="ZQL home">
          <Mark />
          <span>zql</span>
        </Link>
        <nav aria-label="Main">
          {links.map(({ href, title }) => (
            <Link
              key={href}
              href={href}
              aria-current={pathname.startsWith(href) ? "page" : undefined}
            >
              {title}
            </Link>
          ))}
        </nav>
        <a className="x-link" href={site.xUrl} aria-label="ZQL on X">
          <XMark />
        </a>
        <a className="button quiet small github" href={site.repoUrl} aria-label="ZQL on GitHub">
          <GitHubMark />
          <span>GitHub</span>
        </a>
      </div>
    </header>
  );
}
