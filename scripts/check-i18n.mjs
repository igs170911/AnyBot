// No Chinese shown on screen may be written in code: it lives in
// web/src/i18n/ (and, for the server's own messages, its translation table).
// This counts, per file, lines that still carry Chinese:
//   web/src/**/*.ts(x)   outside i18n/ and tests, comments ignored
//   crates/*/src/**/*.rs Chinese inside string literals, before #[cfg(test)],
//                        comments ignored, test files skipped
// Files that still have some are listed with their counts in
// scripts/i18n-allow.json: a count may only go down, a new file must have 0.
// Prompts sent to the model are not shown on screen and are skipped (MODEL).
//   node scripts/check-i18n.mjs          check
//   node scripts/check-i18n.mjs --print  print the counts (refresh the list after moving strings)
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "..");
const allowFile = path.join(root, "scripts/i18n-allow.json");
const CJK = /[㐀-鿿豈-﫿]/;
const MODEL = [
  "crates/agent/src/prompt.rs",
  "crates/agent/src/prompt/",
  "crates/agent/src/files/words.rs",
  "crates/agent/src/words.rs",
  "crates/provider/src/words.rs",
  "crates/store/src/secrets/words.rs",
  // the scripted test agent speaks Chinese so the tests can check what reaches the chat
  "crates/provider/src/bin/fake_acp_agent.rs",
];
// The server's own translation tables are the place for Chinese, like web/src/i18n/.
const CATALOG = ["crates/core/src/catalog/"];

function* walk(dir, ext) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) {
      if (e.name !== "node_modules" && e.name !== "tests") yield* walk(p, ext);
    } else if (ext.test(e.name)) yield p;
  }
}

/** Drop block comments and `//` line comments (not `://` in URLs). */
function stripComments(text) {
  return text
    .replace(/\/\*[\s\S]*?\*\//g, (m) => m.replace(/[^\n]/g, ""))
    .replace(/(^|[^:"'`])\/\/.*$/gm, "$1");
}

function webCount(text) {
  return stripComments(text)
    .split("\n")
    .filter((l) => CJK.test(l)).length;
}

function rustCount(text) {
  // Only an inline `#[cfg(test)] mod x { … }` ends the live code; a `mod x;` line does not.
  const cut = text.search(/#\[cfg\(test\)\]\s*mod\s+\w+\s*\{/);
  const live = stripComments(cut < 0 ? text : text.slice(0, cut));
  return live.split("\n").filter((l) => /"[^"\n]*[㐀-鿿]/.test(l))
    .length;
}

const found = {};
const rel = (p) => path.relative(root, p).split(path.sep).join("/");
for (const f of walk(path.join(root, "web/src"), /\.tsx?$/)) {
  const r = rel(f);
  if (r.startsWith("web/src/i18n/") || /\.test\./.test(r)) continue;
  const n = webCount(readFileSync(f, "utf8"));
  if (n) found[r] = n;
}
for (const c of readdirSync(path.join(root, "crates"))) {
  const src = path.join(root, "crates", c, "src");
  try {
    readdirSync(src);
  } catch {
    continue;
  }
  for (const f of walk(src, /\.rs$/)) {
    const r = rel(f);
    if (/(^|\/)tests?\.rs$|_tests?\.rs$|(^|\/)test_support(\/|\.rs$)/.test(r) || [...MODEL, ...CATALOG].some((m) => r.startsWith(m)))
      continue;
    const n = rustCount(readFileSync(f, "utf8"));
    if (n) found[r] = n;
  }
}

if (process.argv.includes("--print")) {
  const sorted = Object.fromEntries(Object.entries(found).sort());
  console.log(JSON.stringify(sorted, null, 2));
  process.exit(0);
}

const allow = JSON.parse(readFileSync(allowFile, "utf8"));
let bad = false;
for (const [r, n] of Object.entries(found)) {
  if (n > (allow[r] ?? 0)) {
    bad = true;
    console.error(
      `${r}: ${n} line(s) with Chinese (allowed ${allow[r] ?? 0}); put the text in web/src/i18n/ and use t()`,
    );
  }
}
if (bad) process.exit(1);
