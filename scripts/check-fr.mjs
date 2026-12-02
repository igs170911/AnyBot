// Every in-scope FR/NFR id must be named by at least one test (NFR-sys-24).
// The ids come from scripts/fr-scope.json (`ids`, refreshed from the spec pages
// by scripts/fr-scope.py); in scope = `ids` minus `later`. A test names an id
// with a comment such as `// FR-gate-16` (Rust, TS) next to the test that
// proves it. Counted as tests: any .rs under a tests/ folder, `tests.rs`,
// `*_tests.rs`, the inline `#[cfg(test)] mod tests { … }` of any other
// .rs file, web/src/**/*.test.ts(x) and web/e2e/**/*.spec.ts.
// `untested` lists in-scope ids that have no test yet, each with a reason; it
// may only shrink (an id there that a test now names must be removed).
//   node scripts/check-fr.mjs           check
//   node scripts/check-fr.mjs --list    print each in-scope id and where it is named
import { existsSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "..");
const scope = JSON.parse(
  readFileSync(path.join(import.meta.dirname, "fr-scope.json"), "utf8"),
);
const ID = /\bN?FR-[a-z]+-\d+\b/g;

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
    if (
      /^crates\/.*\/tests\//.test(rel) ||
      base === "tests" ||
      base.endsWith("_tests")
    ) {
      return text;
    }
    const at = text.search(/#\[cfg\(test\)\]\s*mod \w+\s*\{/);
    return at < 0 ? "" : text.slice(at);
  }
  if (/^web\/src\/.*\.test\.tsx?$/.test(rel)) return text;
  if (/^web\/e2e\/.*\.spec\.ts$/.test(rel)) return text;
  return "";
}

/** id -> files whose tests name it. */
function named() {
  const where = new Map();
  const roots = [
    [path.join(root, "crates"), (p) => p.endsWith(".rs")],
    [path.join(root, "web", "src"), (p) => /\.test\.tsx?$/.test(p)],
    [path.join(root, "web", "e2e"), (p) => p.endsWith(".spec.ts")],
  ];
  for (const [dir, keep] of roots) {
    for (const f of files(dir, keep)) {
      const rel = path.relative(root, f).split(path.sep).join("/");
      const text = testText(rel, readFileSync(f, "utf8"));
      for (const id of new Set(text.match(ID) ?? [])) {
        if (!where.has(id)) where.set(id, []);
        where.get(id).push(rel);
      }
    }
  }
  return where;
}

const ids = new Set(scope.ids);
const where = named();
const problems = [];
for (const section of ["later", "untested"]) {
  for (const id of Object.keys(scope[section])) {
    if (!ids.has(id)) problems.push(`${section}: ${id} is not on any spec page`);
  }
}
for (const id of Object.keys(scope.later)) {
  if (id in scope.untested) problems.push(`${id} is in both later and untested`);
}
const inScope = scope.ids.filter((id) => !(id in scope.later));
for (const id of inScope) {
  const has = where.has(id);
  if (!has && !(id in scope.untested)) {
    problems.push(`${id}: no test names it (tag the test that proves it)`);
  }
  if (has && id in scope.untested) {
    problems.push(`${id}: named by ${where.get(id)[0]}; remove it from untested`);
  }
}
for (const [id, at] of where) {
  if (!ids.has(id)) problems.push(`${id} (${at[0]}) is not on any spec page`);
}

if (process.argv.includes("--list")) {
  for (const id of inScope) {
    console.log(`${id}\t${(where.get(id) ?? ["-"]).join(" ")}`);
  }
}
if (problems.length > 0) {
  console.error(`check-fr: ${problems.length} problem(s)`);
  for (const p of problems) console.error(`  ${p}`);
  process.exit(1);
}
const untested = Object.keys(scope.untested).length;
console.log(
  `check-fr: ${inScope.length - untested} of ${inScope.length} in-scope ids named by a test (${untested} untested, ${Object.keys(scope.later).length} later)`,
);
