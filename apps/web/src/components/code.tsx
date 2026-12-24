import { highlight } from "@/lib/highlight";

/** ZQL source with syntax colours. */
export function Zql({ children }: { children: string }) {
  return highlight(children).map(({ text, type }, index) =>
    type === "plain" || type === "name" ? (
      text
    ) : (
      <span key={index} className={`tok-${type}`}>
        {text}
      </span>
    ),
  );
}

/** A code block. ZQL is highlighted; other languages are shown as written. */
export function Code({ language, children }: { language?: string; children: string }) {
  return (
    <pre className="code" data-native-scroll tabIndex={0}>
      <code>{language === "zql" ? <Zql>{children}</Zql> : children}</code>
    </pre>
  );
}
