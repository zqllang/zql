export type TokenClass = "keyword" | "constant" | "comment" | "string" | "number" | "name" | "plain";

export const KEYWORDS = ["PROVE", "EXISTS", "FROM", "WHERE", "AND", "OR", "NOT"];
const CONSTANTS = ["TRUE", "FALSE"];

const TOKEN = /(--[^\n]*)|('[^'\n]*'?)|([A-Za-z_][A-Za-z0-9_]*)|(\d[\d_]*)|([\s\S])/g;

/** Split ZQL source into classed runs. For display only; the compiler has its own lexer. */
export function highlight(source: string): { text: string; type: TokenClass }[] {
  const runs: { text: string; type: TokenClass }[] = [];
  for (const [text, comment, string, word, number] of source.matchAll(TOKEN)) {
    let type: TokenClass = "plain";
    if (comment) type = "comment";
    else if (string) type = "string";
    else if (number) type = "number";
    else if (word) {
      const upper = word.toUpperCase();
      if (KEYWORDS.includes(upper)) type = "keyword";
      else if (CONSTANTS.includes(upper)) type = "constant";
      else type = "name";
    }
    runs.push({ text, type });
  }
  return runs;
}
