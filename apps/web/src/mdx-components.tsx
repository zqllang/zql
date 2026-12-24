import type { MDXComponents } from "mdx/types";
import Link from "next/link";
import { type ComponentProps, isValidElement, type ReactNode } from "react";

import { Code } from "@/components/code";

const slug = (children: ReactNode) =>
  String(children)
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");

const components: MDXComponents = {
  h2: ({ children }) => <h2 id={slug(children)}>{children}</h2>,
  h3: ({ children }) => <h3 id={slug(children)}>{children}</h3>,
  a: ({ href = "", children }) =>
    href.startsWith("/") && !href.startsWith("/downloads/") ? (
      <Link href={href}>{children}</Link>
    ) : (
      <a href={href}>{children}</a>
    ),
  pre: ({ children }) => {
    if (!isValidElement<ComponentProps<"code">>(children)) return <pre>{children}</pre>;
    const { className, children: source } = children.props;
    return (
      <Code language={className?.replace("language-", "")}>{String(source).trimEnd()}</Code>
    );
  },
  table: ({ children }) => (
    <div className="table" data-native-scroll tabIndex={0}>
      <table>{children}</table>
    </div>
  ),
};

export function useMDXComponents(): MDXComponents {
  return components;
}
