// Crate dependency direction (AGENTS.md section 9, "依賴方向"): the workspace
// crates may only depend on each other along the map in scripts/deps-allowed.json
// (normal and build deps; dev-deps are not checked). Any other edge, and any
// workspace crate missing from the map, fails.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "..");
const allowed = JSON.parse(
  readFileSync(path.join(import.meta.dirname, "deps-allowed.json"), "utf8"),
);
const meta = JSON.parse(
  execFileSync(
    "cargo",
    ["metadata", "--no-deps", "--format-version", "1", "--offline"],
    { cwd: root, maxBuffer: 64 * 1024 * 1024 },
  ),
);

const members = new Set(meta.packages.map((p) => p.name));
let bad = false;
for (const pkg of meta.packages) {
  const ok = allowed[pkg.name];
  if (!ok) {
    bad = true;
    console.error(
      `${pkg.name}: not in scripts/deps-allowed.json (add it with its allowed deps, and update AGENTS.md section 9)`,
    );
    continue;
  }
  for (const d of pkg.dependencies) {
    if (d.kind === "dev" || !members.has(d.name)) continue;
    if (!ok.includes(d.name)) {
      bad = true;
      console.error(
        `${pkg.name} -> ${d.name}: dependency direction not allowed (allowed for ${pkg.name}: ${ok.join(", ") || "none"}). See AGENTS.md section 9.`,
      );
    }
  }
}
for (const name of Object.keys(allowed)) {
  if (!members.has(name)) {
    bad = true;
    console.error(`${name}: in scripts/deps-allowed.json but not a workspace crate`);
  }
}
process.exit(bad ? 1 : 0);
