// Crate dependency boundaries: workspace crates may only depend on each other
// along `workspace` in scripts/deps-allowed.json, and restricted external crates
// (SQLite, HTTP server, outbound HTTP/WS) may only appear in `external`
// (normal and build deps; dev-deps are not checked).
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import path from "node:path";

export function checkDeps(meta, config) {
  const workspace = config.workspace ?? {};
  const external = config.external ?? {};
  const members = new Set(meta.packages.map((p) => p.name));
  const errors = [];

  for (const pkg of meta.packages) {
    const ok = workspace[pkg.name];
    if (!ok) {
      errors.push(
        `${pkg.name}: not in scripts/deps-allowed.json workspace map (add it with its allowed deps, and update docs/ARCHITECTURE.md)`,
      );
      continue;
    }
    for (const d of pkg.dependencies) {
      if (d.kind === "dev") continue;
      if (members.has(d.name)) {
        if (!ok.includes(d.name)) {
          errors.push(
            `${pkg.name} -> ${d.name}: dependency direction not allowed (allowed for ${pkg.name}: ${ok.join(", ") || "none"}). Update design or scripts/deps-allowed.json.`,
          );
        }
        continue;
      }
      const allowedUsers = external[d.name];
      if (allowedUsers && !allowedUsers.includes(pkg.name)) {
        errors.push(
          `${pkg.name} -> ${d.name}: restricted external crate (only ${allowedUsers.join(", ")} may depend on ${d.name}; move IO to an allowed crate or update scripts/deps-allowed.json).`,
        );
      }
    }
  }

  for (const name of Object.keys(workspace)) {
    if (!members.has(name)) {
      errors.push(`${name}: in scripts/deps-allowed.json workspace map but not a workspace crate`);
    }
  }
  for (const [dep, users] of Object.entries(external)) {
    for (const u of users) {
      if (!members.has(u)) {
        errors.push(`${u}: in scripts/deps-allowed.json external.${dep} but not a workspace crate`);
      }
    }
  }
  return errors;
}

if (process.argv[1] === import.meta.filename) {
  const root = path.resolve(import.meta.dirname, "..");
  const config = JSON.parse(
    readFileSync(path.join(import.meta.dirname, "deps-allowed.json"), "utf8"),
  );
  const meta = JSON.parse(
    execFileSync(
      "cargo",
      ["metadata", "--no-deps", "--format-version", "1", "--offline"],
      { cwd: root, maxBuffer: 64 * 1024 * 1024 },
    ),
  );
  const errors = checkDeps(meta, config);
  for (const e of errors) console.error(e);
  process.exit(errors.length ? 1 : 0);
}
