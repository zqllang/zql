"use client";

import type { Diagnostic } from "@zql/sdk";
import type * as Monaco from "monaco-editor/editor/editor.api";
import { useEffect, useRef, useState } from "react";

import { KEYWORDS } from "@/lib/highlight";

const LANGUAGE = "zql";
const OWNER = "zql-compiler";

function register(monaco: typeof Monaco) {
  if (monaco.languages.getLanguages().some(({ id }) => id === LANGUAGE)) return;
  monaco.languages.register({ id: LANGUAGE });
  monaco.languages.setLanguageConfiguration(LANGUAGE, {
    comments: { lineComment: "--" },
    brackets: [["(", ")"]],
    autoClosingPairs: [
      { open: "(", close: ")" },
      { open: "'", close: "'" },
    ],
  });
  monaco.languages.setMonarchTokensProvider(LANGUAGE, {
    ignoreCase: true,
    keywords: KEYWORDS,
    constants: ["TRUE", "FALSE"],
    tokenizer: {
      root: [
        [/--.*$/, "comment"],
        [/'[^']*'?/, "string"],
        [/\d[\d_]*/, "number"],
        [
          /[a-z_]\w*/,
          { cases: { "@keywords": "keyword", "@constants": "constant", "@default": "identifier" } },
        ],
        [/[=<>!]+/, "operator"],
      ],
    },
  });
  monaco.languages.registerCompletionItemProvider(LANGUAGE, {
    provideCompletionItems(model, position) {
      const word = model.getWordUntilPosition(position);
      const range = {
        startLineNumber: position.lineNumber,
        endLineNumber: position.lineNumber,
        startColumn: word.startColumn,
        endColumn: word.endColumn,
      };
      const { Keyword, Field } = monaco.languages.CompletionItemKind;
      // Only complete what can be proven.
      const keywords = ["PROVE", "EXISTS", "FROM", "WHERE", "AND", "true"];
      return {
        suggestions: [
          ...keywords.map((label) => ({ label, insertText: label, kind: Keyword, range })),
          ...["note", "zcash.orchard", "note.unspent", "note.value"].map((label) => ({
            label,
            insertText: label,
            kind: Field,
            range,
          })),
        ],
      };
    },
  });
  monaco.editor.defineTheme(LANGUAGE, {
    base: "vs-dark",
    inherit: true,
    rules: [
      { token: "", foreground: "f4ecdd" },
      { token: "keyword", foreground: "f4b728" },
      { token: "constant", foreground: "ffd98a" },
      { token: "number", foreground: "ffd98a" },
      { token: "string", foreground: "d9c7a0" },
      { token: "comment", foreground: "8d8577" },
      { token: "operator", foreground: "aaa191" },
    ],
    colors: {
      "editor.background": "#0c0c0b",
      "editor.foreground": "#f4ecdd",
      "editor.lineHighlightBackground": "#191917",
      "editor.lineHighlightBorder": "#00000000",
      "editor.selectionBackground": "#f4b72840",
      "editorCursor.foreground": "#f4b728",
      "editorLineNumber.foreground": "#5e594f",
      "editorLineNumber.activeForeground": "#aaa191",
      "editorError.foreground": "#f0785a",
      "editorWidget.background": "#191917",
      "editorWidget.border": "#45413a",
      "editorSuggestWidget.selectedBackground": "#2c2a26",
      focusBorder: "#f4b728",
    },
  });
}

interface Props {
  /** The editor owns its text after this. Writing it back while typing would move the cursor. */
  initialValue: string;
  diagnostics: Diagnostic[];
  onChange: (value: string) => void;
}

/** Monaco with ZQL highlighting. Error markers come from the ZQL compiler. */
export function ZqlEditor({ initialValue, diagnostics, onChange }: Props) {
  const host = useRef<HTMLDivElement>(null);
  const editor = useRef<Monaco.editor.IStandaloneCodeEditor>(undefined);
  const [monaco, setMonaco] = useState<typeof Monaco>();
  const latest = useRef({ initialValue, onChange });
  latest.current = { initialValue, onChange };

  useEffect(() => {
    let disposed = false;
    void (async () => {
      (self as Window & { MonacoEnvironment?: Monaco.Environment }).MonacoEnvironment = {
        getWorker: () =>
          new Worker(
            new URL("monaco-editor/editor/editor.worker", import.meta.url),
            { type: "module" },
          ),
      };
      const [module] = await Promise.all([
        import("monaco-editor/editor/editor.api"),
        import("monaco-editor/editor/contrib/suggest/browser/suggestController"),
        import("monaco-editor/editor/contrib/hover/browser/hoverContribution"),
        import("monaco-editor/editor/contrib/comment/browser/comment"),
      ]);
      await document.fonts.ready;
      if (disposed || !host.current) return;
      register(module);
      const instance = module.editor.create(host.current, {
        value: latest.current.initialValue,
        language: LANGUAGE,
        theme: LANGUAGE,
        automaticLayout: true,
        fontFamily: getComputedStyle(host.current).fontFamily,
        fontSize: 16,
        lineHeight: 28,
        lineNumbersMinChars: 3,
        minimap: { enabled: false },
        overviewRulerLanes: 0,
        padding: { top: 20, bottom: 20 },
        renderLineHighlight: "line",
        scrollBeyondLastLine: false,
        scrollbar: { alwaysConsumeMouseWheel: false },
        ariaLabel: "ZQL query editor",
        // Leave Tab to keyboard users; queries need no indentation.
        tabFocusMode: true,
        // Enter always starts a new line. Tab accepts a suggestion.
        acceptSuggestionOnEnter: "off",
      });
      instance.onDidChangeModelContent(() => latest.current.onChange(instance.getValue()));
      editor.current = instance;
      setMonaco(module);
    })();
    return () => {
      disposed = true;
      editor.current?.dispose();
    };
  }, []);

  useEffect(() => {
    const model = editor.current?.getModel();
    if (!monaco || !model) return;
    monaco.editor.setModelMarkers(
      model,
      OWNER,
      diagnostics.map(({ code, message, help, start, end }) => ({
        severity: monaco.MarkerSeverity.Error,
        code,
        message: help ? `${message}\n${help}` : message,
        startLineNumber: start.line,
        startColumn: start.column,
        endLineNumber: end.line,
        // Errors at the end of input are empty ranges; widen them to be visible.
        endColumn: Math.max(end.column, start.column + 1),
      })),
    );
  }, [monaco, diagnostics]);

  return <div ref={host} style={{ height: "100%", fontFamily: "var(--mono)" }} />;
}
