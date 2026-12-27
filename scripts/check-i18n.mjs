// No Chinese shown on screen may be written in code: it lives in
// web/src/i18n/ (and, for the server's own messages, its translation table).
// Any line that still carries Chinese fails the check, in:
//   web/src/**/*.ts(x)   outside i18n/ and tests, comments ignored
//   crates/*/src/**/*.rs and desktop/src/**/*.rs: Chinese inside string literals, before an inline
//                        #[cfg(test)] mod, comments ignored, test files skipped
// Prompts and tool words sent to the model (MODEL) and the server's own
// translation tables (CATALOG) are the other places Chinese may live.
//   node scripts/check-i18n.mjs          check
//   node scripts/check-i18n.mjs --print  print the count per file
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "..");
const CJK = /[㐀-鿿豈-﫿]/;
const MODEL = [
  "crates/agent/src/prompt.rs",
  "crates/agent/src/prompt/",
  "crates/files/src/keep/review/words.rs",
  "crates/files/src/words.rs",
  "crates/browser/src/words.rs",
  "crates/memory/src/words.rs",
  // the instruction the embedding model reads before a question (#66)
  "crates/embed/src/spec.rs",
  "crates/sandbox/src/words.rs",
  "crates/agent/src/words.rs",
  // what the engine says about /plan, /goal and /check, and the check of a goal
  "crates/agent/src/goal_words.rs",
  // the format of a summary, and what is said where one could not be written
  "crates/agent/src/summary_words.rs",
  "crates/agent/src/verify_words.rs",
  // what a side question (/btw) is asked with
  "crates/agent/src/aside_words.rs",
  // how to work on code in a project folder
  "crates/agent/src/code_words.rs",
  "crates/tools/src/words.rs",
  "crates/provider/src/words.rs",
  // the words the rules look for in text and say to the model (09-2)
  "crates/core/src/rules/words.rs",
  // what propose_rule tells the model
  "crates/gate/src/words.rs",
  "crates/store/src/secrets/words.rs",
  // the button texts that send what is in a box (browser and screen tools)
  "crates/store/src/send_words.rs",
  // what the screen tool tells the model about posting and stale numbers (#685)
  "crates/screen/src/page_words.rs",
  "crates/screen/src/post_words.rs",
  "crates/skills/src/words.rs",
  "crates/machine/src/words.rs",
  "crates/screen/src/words.rs",
  // what a workflow card asks a Bot or a model, and the 「{結果}」 mark
  "crates/flows/src/words.rs",
  // what the workflow tool tells the model
  "crates/flows/src/tool_words.rs",
  // the scripted test agent speaks Chinese so the tests can check what reaches the chat
  "crates/provider/src/bin/fake_acp_agent.rs",
];
// The server's own translation tables are the place for Chinese, like web/src/i18n/.
const CATALOG = ["crates/core/src/catalog/", "desktop/src/catalog/"];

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
// every crate's src, and the desktop shell's (its own workspace, M6-6)
const rustSrcs = [
  ...readdirSync(path.join(root, "crates")).map((c) => path.join(root, "crates", c, "src")),
  path.join(root, "desktop", "src"),
];
for (const src of rustSrcs) {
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

for (const [r, n] of Object.entries(found)) {
  console.error(
    `${r}: ${n} line(s) with Chinese; put the text in web/src/i18n/ (screen) or the server catalog, or in a MODEL words file (prompts)`,
  );
}
if (Object.keys(found).length > 0) process.exit(1);
