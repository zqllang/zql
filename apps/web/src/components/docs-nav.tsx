"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";

import { docs } from "@/lib/site";

/** Sidebar on wide screens, a menu on narrow ones. */
export function DocsNav({ className }: { className?: string }) {
  const pathname = usePathname();
  const links = (
    <ul>
      {docs.map(({ href, title }) => (
        <li key={href}>
          <Link href={href} aria-current={pathname === href ? "page" : undefined}>
            {title}
          </Link>
        </li>
      ))}
    </ul>
  );
  const current = docs.find(({ href }) => href === pathname);
  return (
    <nav aria-label="Documentation" className={className}>
      <div data-wide>{links}</div>
      <details key={pathname}>
        <summary>{current?.title ?? "Contents"}</summary>
        {links}
      </details>
    </nav>
  );
}

/** Links to the previous and next page. */
export function DocsPager({ className }: { className?: string }) {
  const index = docs.findIndex(({ href }) => href === usePathname());
  const previous = docs[index - 1];
  const next = docs[index + 1];
  return (
    <nav aria-label="Previous and next page" className={className}>
      {previous && (
        <Link className="link" href={previous.href}>
          Previous: {previous.title}
        </Link>
      )}
      {next && (
        <Link className="link" href={next.href}>
          Next: {next.title}
        </Link>
      )}
    </nav>
  );
}
