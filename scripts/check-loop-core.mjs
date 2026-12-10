// The loop core stays small (NFR-loop-7, docs/ARCHITECTURE.md section 7): the
// state machine and the turn state it works on together are at most LIMIT
// lines, counted like `wc -l` (every line, comments and blank lines included).
// The file list and the limit live here only; the counting rule is fixed.
//   node scripts/check-loop-core.mjs
import { readFileSync } from "node:fs";
import path from "node:path";

const LIMIT = 500;
const CORE = ["crates/agent/src/turn/machine.rs", "crates/agent/src/turn.rs"];

const root = path.resolve(import.meta.dirname, "..");

/** Lines as `wc -l` counts them: newline characters. */
export function wcLines(text) {
  let n = 0;
  for (const ch of text) if (ch === "\n") n++;
  return n;
}

function main() {
  const counts = CORE.map((f) => {
    try {
      return [f, wcLines(readFileSync(path.join(root, f), "utf8"))];
    } catch {
      console.error(
        `loop core: ${f} is missing; if the core moved, update CORE in scripts/check-loop-core.mjs and docs/ARCHITECTURE.md section 7`,
      );
      process.exit(1);
    }
  });
  const total = counts.reduce((sum, [, n]) => sum + n, 0);
  if (total > LIMIT) {
    console.error(`loop core is ${total} lines, over ${LIMIT} (NFR-loop-7):`);
    for (const [f, n] of counts) console.error(`  ${String(n).padStart(4)} ${f}`);
    console.error(
      "Split by responsibility into crates/agent/src/turn/<part>.rs (see docs/ARCHITECTURE.md section 7); do not change how it is counted.",
    );
    process.exit(1);
  }
}

main();
