// Every invariant in docs/INVARIANTS.md must be named by at least one test (#690).
// An invariant is a line in that file starting with `- **INV-<area>-<n>**`
// (area in lowercase ASCII, e.g. INV-event-1). A test names it with a comment
// such as `// INV-event-1` next to the property or state-machine test that
// proves it. Counted as tests: the same files as scripts/check-fr.mjs (any .rs
// under a tests/ folder, `tests.rs`, `*_tests.rs`, the inline
// `#[cfg(test)] mod tests { … }` of any other .rs, web/src/**/*.test.ts(x),
// web/e2e/**/*.spec.ts). A test naming an id that is not in the file fails too.
//   node scripts/check-invariants.mjs           check
//   node scripts/check-invariants.mjs --list    print each id and where it is named
import { existsSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "..");
const ID = /\bINV-[a-z]+-\d+\b/g;
const doc = path.join(root, "docs", "INVARIANTS.md");

function* files(dir, keep) {
  if (!existsSync(dir)) return;
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    if (e.name === "node_modules") continue;
    const p = path.join(dir, e.name);
    if (e.isDirectory()) yield* files(p, keep);
    else if (keep(p)) yield p;
  }
}

/** The test part of a source file, or "" when it has none. */
function testText(rel, text) {
  if (rel.endsWith(".rs")) {
    const base = path.basename(rel, ".rs");
    if (/^crates\/.*\/tests\//.test(rel) || base === "tests" || base.endsWith("_tests")) {
      return text;
    }
    const at = text.search(/#\[cfg\(test\)\]\s*mod \w+\s*\{/);
    return at < 0 ? "" : text.slice(at);
  }
  if (/^web\/src\/.*\.test\.tsx?$/.test(rel)) return text;
  if (/^web\/e2e\/.*\.spec\.ts$/.test(rel)) return text;
  return "";
}

const listed = new Map();
const problems = [];
for (const [n, line] of readFileSync(doc, "utf8").split("\n").entries()) {
  const m = line.match(/^- \*\*(INV-[a-z]+-\d+)\*\*/);
  if (!m) continue;
  if (listed.has(m[1])) problems.push(`${m[1]} is listed twice in docs/INVARIANTS.md (line ${n + 1})`);
  listed.set(m[1], n + 1);
}

const where = new Map();
const roots = [
  [path.join(root, "crates"), (p) => p.endsWith(".rs")],
  [path.join(root, "web", "src"), (p) => /\.test\.tsx?$/.test(p)],
  [path.join(root, "web", "e2e"), (p) => p.endsWith(".spec.ts")],
];
for (const [dir, keep] of roots) {
  for (const f of files(dir, keep)) {
    const rel = path.relative(root, f).split(path.sep).join("/");
    for (const id of new Set(testText(rel, readFileSync(f, "utf8")).match(ID) ?? [])) {
      if (!where.has(id)) where.set(id, []);
      where.get(id).push(rel);
    }
  }
}

for (const id of listed.keys()) {
  if (!where.has(id)) {
    problems.push(`${id}: no test names it; write the property or state-machine test that proves it and tag it // ${id}`);
  }
}
for (const [id, at] of where) {
  if (!listed.has(id)) problems.push(`${id} (${at[0]}) is not in docs/INVARIANTS.md; add it there with one plain sentence`);
}
if (process.argv.includes("--list")) {
  for (const id of listed.keys()) console.log(`${id}\t${(where.get(id) ?? ["-"]).join(" ")}`);
}
if (problems.length > 0) {
  console.error(`check-invariants: ${problems.length} problem(s)`);
  for (const p of problems) console.error(`  ${p}`);
  process.exit(1);
}
console.log(`check-invariants: ${listed.size} invariants, each named by a test`);
