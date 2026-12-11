// A tool that wraps another (`impl Tool for X` whose name() is the inner tool's) must pass on what the agent asks of
// the inner one besides running it. 12-11: four wrappers (permits, a Bot's own desktop, the screen queue, the
// evaluation's log) left out `one_at_a_time`, so the screen's calls of one step still ran side by side and typed into
// each other's fields, twice after it was "fixed".
//   node scripts/check-tool-wrappers.mjs
import { existsSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "..");
/** What a wrapper must pass on (the trait's methods with a default the agent reads). */
const MUST = ["one_at_a_time", "ready", "kind", "category"];

function* files(dir) {
  if (!existsSync(dir)) return;
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    if (e.name === "target" || e.name === "node_modules") continue;
    const p = path.join(dir, e.name);
    if (e.isDirectory()) yield* files(p);
    else if (p.endsWith(".rs")) yield p;
  }
}

/** The text of the block that starts at the `{` at `open`. */
function block(text, open) {
  let depth = 0;
  for (let i = open; i < text.length; i++) {
    if (text[i] === "{") depth++;
    else if (text[i] === "}" && --depth === 0) return text.slice(open, i + 1);
  }
  return text.slice(open);
}

const bad = [];
for (const file of files(path.join(root, "crates"))) {
  const text = readFileSync(file, "utf8");
  const impl = /impl\s+(?:anybot_tools::)?Tool\s+for\s+(\w+)\s*\{/g;
  for (let m; (m = impl.exec(text)); ) {
    const body = block(text, m.index + m[0].length - 1);
    const name = /fn name\(&self\)[^{]*\{\s*self\.(\w+)\.name\(\)/.exec(body);
    if (!name) continue;
    const field = name[1];
    const missing = MUST.filter((f) => !new RegExp(`fn ${f}\\(&self\\)[^{]*\\{[^}]*self\\.${field}\\.${f}\\(\\)`).test(body));
    if (missing.length) {
      const line = text.slice(0, m.index).split("\n").length;
      bad.push(`${path.relative(root, file)}:${line} ${m[1]} wraps self.${field} but does not pass on: ${missing.join(", ")}`);
    }
  }
}
if (bad.length) {
  console.error("check-tool-wrappers: a tool wrapper must pass these on to the tool it wraps:");
  for (const b of bad) console.error("  " + b);
  console.error(`fix: add for each one  fn <name>(&self) -> … { self.<inner>.<name>() }`);
  process.exit(1);
}
console.log("check-tool-wrappers: ok");
