/** The things the Bot offers to do next: a last ```next block of its answer, one per line, drawn as buttons. */

/** The block at the very end, closed or still arriving; one inside another block is not at the end. */
const BLOCK = /(?:^|\n)```next[ \t]*(?:\n([^`]*))?`{0,3}\s*$/;
const MOST = 3;
/** Longer than this is not something to press. */
const LONGEST = 60;

export type Next = { answer: string; next: string[] };

/** An answer without its block, and what the block offers; an answer that is only the block stays whole. */
export function splitNext(text: string): Next {
  const m = BLOCK.exec(text);
  const answer = m ? text.slice(0, m.index).trimEnd() : "";
  if (!m || !answer) return { answer: text, next: [] };
  const lines = (m[1] ?? "")
    .split("\n")
    .map((l) => l.replace(/^\s*(?:[-*+]|\d+[.)])\s+/, "").trim())
    .filter((l) => l && l.length <= LONGEST);
  return { answer, next: [...new Set(lines)].slice(0, MOST) };
}
