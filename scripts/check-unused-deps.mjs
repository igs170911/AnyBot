// Unused dependencies: every name under [dependencies] (also the target
// tables, build-dependencies are skipped) of a crate must show up in that
// crate's src or build script as `name::`, `use name`, `extern crate name`,
// or inside an attribute/derive path (`name::`/`name(`). `-` counts as `_`.
// A crate that is only needed for its features (no code path) cannot be told
// apart from an unused one: list it in the NO_CODE map below with the reason.
import { readdirSync, readFileSync, existsSync } from "node:fs";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "..");
const NO_CODE = {};

function* rsFiles(dir) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) yield* rsFiles(p);
    else if (e.name.endsWith(".rs")) yield p;
  }
}

function depNames(toml) {
  const names = [];
  let section = "";
  for (const raw of toml.split("\n")) {
    const line = raw.trim();
    const head = line.match(/^\[(.+)\]$/);
    if (head) {
      section = head[1];
      continue;
    }
    const isDeps = section === "dependencies" || /^target\..+\.dependencies$/.test(section);
    const m = line.match(/^([A-Za-z0-9_-]+)\s*=/);
    if (isDeps && m) names.push(m[1]);
  }
  return names;
}

let bad = false;
for (const c of readdirSync(path.join(root, "crates"))) {
  const dir = path.join(root, "crates", c);
  const tomlFile = path.join(dir, "Cargo.toml");
  if (!existsSync(tomlFile)) continue;
  const names = depNames(readFileSync(tomlFile, "utf8"));
  const dirs = ["src", "tests", "build.rs"].map((d) => path.join(dir, d)).filter(existsSync);
  const code = dirs
    .flatMap((d) => (d.endsWith(".rs") ? [d] : [...rsFiles(d)]))
    .map((f) => readFileSync(f, "utf8"))
    .join("\n");
  for (const name of names) {
    if (NO_CODE[`${c}:${name}`]) continue;
    const id = name.replace(/-/g, "_");
    const used = new RegExp(
      `\\b${id}::|\\buse\\s+${id}\\b|extern\\s+crate\\s+${id}\\b|#\\[${id}\\b`,
    ).test(code);
    if (!used) {
      bad = true;
      console.error(`crates/${c}/Cargo.toml: dependency "${name}" is never used in the crate's code`);
    }
  }
}
process.exit(bad ? 1 : 0);
