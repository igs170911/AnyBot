// A tool that wraps another must pass on what the agent asks of the inner one besides running it. 12-11: four wrappers
// (permits, a Bot's own desktop, the screen queue, the evaluation's log) left out `one_at_a_time`, so the screen's calls
// of one step still ran side by side and typed into each other's fields, twice after it was "fixed". Now they all go
// through `Wraps` (crates/tools/src/wraps.rs), and this checks that
//   1. `Wraps` passes on every method of the `Tool` trait, so a new one with a default cannot be forgotten there;
//   2. no `impl Tool for X` hands its name() to an inner tool by itself.
//   node scripts/check-tool-wrappers.mjs
import { existsSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "..");
const TRAIT = "crates/tools/src/tool.rs";
const WRAPS = "crates/tools/src/wraps.rs";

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

/** The names of the methods in the block that `head` starts in `file`. */
function methods(file, head) {
  const text = readFileSync(path.join(root, file), "utf8");
  const m = head.exec(text);
  if (!m) return null;
  return [...block(text, m.index + m[0].length - 1).matchAll(/^ {4}fn (\w+)/gm)].map((f) => f[1]);
}

const bad = [];
const asked = methods(TRAIT, /pub trait Tool\b[^{]*\{/);
const passed = methods(WRAPS, /impl<\w+: Wraps> Tool for \w+ \{/);
if (!asked?.length || !passed?.length) {
  bad.push(`cannot find the trait Tool in ${TRAIT} or its implementation for every Wraps in ${WRAPS}`);
} else {
  for (const f of asked.filter((f) => !passed.includes(f)))
    bad.push(`${WRAPS} does not pass on ${f}() of the trait Tool: add  fn ${f}(…) { self.inner().${f}(…) }`);
}
for (const file of files(path.join(root, "crates"))) {
  const text = readFileSync(file, "utf8");
  const impl = /impl\s+(?:\w+::)?Tool\s+for\s+(\w+)\s*\{/g;
  for (let m; (m = impl.exec(text)); ) {
    const body = block(text, m.index + m[0].length - 1);
    if (!/fn name\(&self\)[^{]*\{\s*self\.\w+(?:\(\))?\.name\(\)/.test(body)) continue;
    const line = text.slice(0, m.index).split("\n").length;
    bad.push(`${path.relative(root, file)}:${line} ${m[1]} wraps a tool by hand: implement anybot_tools::Wraps instead of Tool`);
  }
}
if (bad.length) {
  console.error("check-tool-wrappers: a tool wrapper must pass everything on to the tool it wraps:");
  for (const b of bad) console.error("  " + b);
  process.exit(1);
}
console.log("check-tool-wrappers: ok");
