// Every non-test .rs file under crates/*/src with more than 80 lines and at
// least one `fn` must have tests: an in-file `#[cfg(test)]`, a sibling
// `<name>/tests.rs` or `<name>_tests.rs`, or a file in crates/<c>/tests/ that
// mentions the module name. Files that still lack tests are listed in
// scripts/test-allow.json (ratchet: the list may only shrink; a listed file
// that now has tests must be removed from it).
//   node scripts/check-tests.mjs          check
//   node scripts/check-tests.mjs --print  print the current list as JSON
import { existsSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "..");
const allowFile = path.resolve(import.meta.dirname, "test-allow.json");
const MIN_LINES = 80;

function* rsFiles(dir) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) yield* rsFiles(p);
    else if (e.name.endsWith(".rs")) yield p;
  }
}

const isTestFile = (rel) => {
  const base = path.basename(rel, ".rs");
  return (
    /(^|\/)(tests|test_support)\//.test(rel) ||
    /\/bin\/fake_/.test(rel) ||
    base === "tests" ||
    base.startsWith("test_") ||
    base.endsWith("_tests") ||
    base === "test_support"
  );
};

function integrationText(crateDir) {
  const dir = path.join(crateDir, "tests");
  if (!existsSync(dir)) return "";
  return [...rsFiles(dir)].map((f) => readFileSync(f, "utf8")).join("\n");
}

function hasTests(file, text, integration) {
  if (/#\[cfg\(test\)\]/.test(text)) return true;
  const stem = file.slice(0, -3);
  if (existsSync(`${stem}/tests.rs`) || existsSync(`${stem}_tests.rs`)) {
    return true;
  }
  const name = path.basename(stem);
  return new RegExp(`\\b${name}\\b`).test(integration);
}

const lacking = [];
for (const c of readdirSync(path.join(root, "crates"))) {
  const crateDir = path.join(root, "crates", c);
  const src = path.join(crateDir, "src");
  if (!existsSync(src)) continue;
  const integration = integrationText(crateDir);
  for (const f of rsFiles(src)) {
    const rel = path.relative(root, f).split(path.sep).join("/");
    if (isTestFile(rel)) continue;
    const text = readFileSync(f, "utf8");
    if (text.split("\n").length - 1 <= MIN_LINES) continue;
    if (!/\bfn\s+\w/.test(text)) continue;
    if (!hasTests(f, text, integration)) lacking.push(rel);
  }
}
lacking.sort();

if (process.argv.includes("--print")) {
  console.log(JSON.stringify(lacking, null, 2));
  process.exit(0);
}

const allow = new Set(JSON.parse(readFileSync(allowFile, "utf8")));
let bad = false;
for (const rel of lacking) {
  if (!allow.has(rel)) {
    bad = true;
    console.error(
      `${rel}: over ${MIN_LINES} lines with functions but no tests (add a #[cfg(test)] mod tests, <name>/tests.rs, or a test in the crate's tests/)`,
    );
  }
}
for (const rel of allow) {
  if (!lacking.includes(rel)) {
    bad = true;
    console.error(
      `${rel}: has tests now (or is gone/small); remove it from scripts/test-allow.json`,
    );
  }
}
process.exit(bad ? 1 : 0);
