// What did this change touch? Used by `make check-fast` and `make e2e-changed`
// so they run only the affected parts. When nothing can be determined it says
// ALL=1: changed-only must never silently skip.
//   node scripts/changed.mjs [--staged | --base <ref>] [--env | --json]
// --staged  files in the index (the pre-commit hook uses this)
// --base    default: working tree + untracked vs `git merge-base HEAD main`
// Output (--env, for `eval`): ALL REASON RUST CRATES("-p a -p b") WEB WEBFILES SPECS DESKTOP
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "..");
const git = (...args) =>
  execFileSync("git", args, { cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
const lines = (s) => s.split("\n").filter(Boolean);

/** Files whose change can affect anything: run everything. */
const GLOBAL =
  /^(Cargo\.(toml|lock)|rust-toolchain(\.toml)?|rustfmt\.toml|clippy\.toml|Makefile|\.githooks\/|scripts\/|web\/(package(-lock)?\.json|tsconfig[^/]*\.json|biome\.json|vite\.config\.ts|vitest\.config\.ts|playwright\.config\.ts|scripts\/)|crates\/[^/]+\/Cargo\.toml)/;
/** Files that need no check at all. */
const DOCS = /^(docs\/|[^/]+\.md$|\.gitignore$|\.github\/)/;
/**
 * Data the checks read, not code: their own checks always run in full anyway
 * (check-fr in make check, check-tests, check-deps, check-ui, check-prompt-budget), so a change here
 * needs no Rust or web test run (使用者 12-04：改什麼就測哪部分).
 */
const DATA = /^(scripts\/(fr-scope|test-allow|deps-allowed|coverage-floor|prompt-budget)\.json|web\/scripts\/ui-allow\.json)$/;

export function changedFiles(mode, base = "main") {
  const files = new Set();
  if (mode === "staged") {
    for (const f of lines(git("diff", "--cached", "--name-only", "--no-renames"))) files.add(f);
  } else {
    const mb = git("merge-base", "HEAD", base).trim();
    for (const f of lines(git("diff", "--name-only", "--no-renames", mb))) files.add(f);
    for (const f of lines(git("ls-files", "--others", "--exclude-standard"))) files.add(f);
  }
  return [...files];
}

/** Workspace crates: dir -> package name, and reverse dependencies (dev included). */
export function workspace() {
  const meta = JSON.parse(
    execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1", "--offline"], {
      cwd: root,
      encoding: "utf8",
      maxBuffer: 1 << 28,
    }),
  );
  const dirs = new Map();
  const names = new Set(meta.packages.map((p) => p.name));
  for (const p of meta.packages) dirs.set(path.relative(root, path.dirname(p.manifest_path)), p.name);
  const rdeps = new Map([...names].map((n) => [n, new Set()]));
  for (const p of meta.packages)
    for (const d of p.dependencies) if (names.has(d.name)) rdeps.get(d.name).add(p.name);
  return { dirs, rdeps };
}

export function affected(direct, rdeps) {
  const out = new Set(direct);
  const stack = [...direct];
  while (stack.length) for (const r of rdeps.get(stack.pop()) ?? []) if (!out.has(r)) (out.add(r), stack.push(r));
  return out;
}

function specsFor(files, all) {
  const map = JSON.parse(readFileSync(path.join(import.meta.dirname, "e2e-map.json"), "utf8"));
  const prefixes = Object.entries(map).filter(([k]) => !k.startsWith("_"));
  const every = readdirSync(path.join(root, "web/e2e")).filter((f) => f.endsWith(".spec.ts"));
  if (all) return { all: true, list: every };
  const out = new Set();
  const grabAll = () => ({ all: true, list: every });
  for (const f of files) {
    if (f.startsWith("web/e2e/")) {
      const base = path.basename(f);
      if (base.endsWith(".spec.ts")) {
        if (existsSync(path.join(root, f))) out.add(base);
      } else {
        // a helper: every spec that imports it (by module name)
        const mod = base.replace(/\.[^.]+$/, "");
        for (const s of every)
          if (readFileSync(path.join(root, "web/e2e", s), "utf8").includes(`/${mod}"`)) out.add(s);
      }
      continue;
    }
    if (!/^(web\/(src|sw|public)|crates)\//.test(f)) {
      if (f.startsWith("web/") && !DOCS.test(f) && !DATA.test(f)) return grabAll();
      continue;
    }
    const hits = prefixes.filter(([k]) => f.startsWith(k));
    if (!hits.length) return grabAll();
    for (const [, v] of hits) {
      if (v.includes("*")) return grabAll();
      for (const s of v) out.add(s);
    }
  }
  return { all: false, list: [...out].filter((s) => every.includes(s)).sort() };
}

export function analyse(files, ws) {
  const r = { all: false, reason: "", rust: false, crates: [], web: false, webFiles: [], specs: [], specsAll: false, desktop: false };
  const global = files.find((f) => GLOBAL.test(f) && !DATA.test(f));
  if (global) {
    r.all = true;
    r.reason = `${global} changed`;
  }
  const direct = new Set();
  for (const f of files) {
    if (DOCS.test(f) || DATA.test(f)) continue;
    const m = f.match(/^(crates\/[^/]+)\//);
    if (m) {
      const name = ws.dirs.get(m[1]);
      if (!name && !r.all) {
        r.all = true;
        r.reason = `${f} is in no known crate`;
      }
      if (name) direct.add(name);
    } else if (f.startsWith("web/") && !f.startsWith("web/e2e/")) {
      r.web = true;
      if (/\.(tsx?|css|json|html)$/.test(f) && existsSync(path.join(root, f))) r.webFiles.push(f.slice(4));
    } else if (f.startsWith("web/e2e/")) {
      r.web = true;
      if (/\.tsx?$/.test(f) && existsSync(path.join(root, f))) r.webFiles.push(f.slice(4));
    } else if (f.startsWith("desktop/")) {
      // the desktop shell is its own cargo workspace: its own fmt and clippy (make desktop-check)
      r.desktop = true;
    } else if (!global && !/^(Cargo|\.|[^/]+$)/.test(f)) {
      // some other top-level folder we know nothing about
      r.all = true;
      r.reason = `${f} is outside crates/ and web/`;
    }
  }
  if (r.all) {
    r.rust = r.web = true;
    r.crates = [...ws.rdeps.keys()].sort();
    const s = specsFor(files, true);
    r.specs = s.list;
    r.specsAll = true;
    return r;
  }
  r.crates = [...affected(direct, ws.rdeps)].sort();
  r.rust = r.crates.length > 0;
  const s = specsFor(files, false);
  r.specs = s.list;
  r.specsAll = s.all;
  return r;
}

function main() {
  const a = process.argv.slice(2);
  const mode = a.includes("--staged") ? "staged" : "base";
  const base = a.includes("--base") ? a[a.indexOf("--base") + 1] : "main";
  let r;
  let files = [];
  try {
    files = changedFiles(mode, base);
    r = analyse(files, workspace());
  } catch (e) {
    r = { all: true, reason: `cannot tell what changed (${String(e.message).split("\n")[0]})`, rust: true, crates: [], web: true, webFiles: [], specs: [], specsAll: true, desktop: true };
  }
  r.files = files;
  if (a.includes("--json")) return console.log(JSON.stringify(r, null, 2));
  const q = (s) => `'${s.replaceAll("'", "'\\''")}'`;
  console.log(`ALL=${r.all ? 1 : 0}`);
  console.log(`REASON=${q(r.reason)}`);
  console.log(`RUST=${r.rust ? 1 : 0}`);
  console.log(`CRATES=${q(r.crates.map((c) => `-p ${c}`).join(" "))}`);
  console.log(`WEB=${r.web ? 1 : 0}`);
  console.log(`WEBFILES=${q(r.webFiles.join(" "))}`);
  console.log(`SPECS=${q(r.specs.map((s) => `e2e/${s}`).join(" "))}`);
  console.log(`SPECSALL=${r.specsAll ? 1 : 0}`);
  console.log(`DESKTOP=${r.desktop ? 1 : 0}`);
  console.log(`NFILES=${files.length}`);
}

if (process.argv[1] === import.meta.filename) main();
