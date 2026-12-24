// Line coverage gate for `make coverage` (scripts/coverage.sh measures first).
// Every crate's src and web/src must each be at least MIN percent, and at
// least its value in scripts/coverage-floor.json. Ratchet: a floor only goes
// up (a floor lower than main's is refused); a run raises each floor to one
// whole point under what it measured, because timing-dependent paths move the
// numbers by a few tenths between runs.
//   node scripts/check-coverage.mjs
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";

const MIN = 95;
const root = path.resolve(import.meta.dirname, "..");
const floorFile = path.join(root, "scripts", "coverage-floor.json");
const rustFile = path.join(root, "target", "cov", "rust.json");
const webFile = path.join(
  root,
  "target",
  "cov",
  "web",
  "coverage-summary.json",
);

/** Lines covered/total per crate from a `cargo llvm-cov --json` export. */
export function rustByCrate(report) {
  const out = {};
  for (const f of report.data[0].files) {
    const m = f.filename
      .split(path.sep)
      .join("/")
      .match(/\/crates\/([^/]+)\/src\//);
    if (!m) continue;
    const c = (out[m[1]] ??= { covered: 0, total: 0 });
    c.covered += f.summary.lines.covered;
    c.total += f.summary.lines.count;
  }
  return out;
}

export const pct = ({ covered, total }) =>
  total === 0 ? 100 : (100 * covered) / total;

/** Problems with the measured numbers against MIN, the floors, and main's floors. */
export function judge(measured, floors, mainFloors) {
  const errors = [];
  for (const [name, n] of Object.entries(measured)) {
    const p = pct(n);
    const need = Math.max(MIN, floors[name] ?? MIN);
    if (p < need)
      errors.push(`${name}: ${p.toFixed(1)}% lines, needs ${need}%`);
  }
  for (const [name, v] of Object.entries(mainFloors)) {
    if ((floors[name] ?? 0) < v)
      errors.push(
        `${name}: floor ${floors[name]} is below main's ${v} (floors only go up)`,
      );
  }
  for (const [name, v] of Object.entries(floors)) {
    if (v < MIN) errors.push(`${name}: floor ${v} is below ${MIN}`);
  }
  return errors;
}

/** Floors raised to one whole point under each measurement. */
export function raise(measured, floors) {
  const next = { ...floors };
  for (const [name, n] of Object.entries(measured)) {
    next[name] = Math.max(next[name] ?? MIN, Math.max(MIN, Math.floor(pct(n)) - 1));
  }
  return next;
}

function mainFloors() {
  try {
    const text = execFileSync(
      "git",
      ["show", "main:scripts/coverage-floor.json"],
      {
        cwd: root,
        encoding: "utf8",
        stdio: ["ignore", "pipe", "ignore"],
      },
    );
    // a crate that was removed has nothing left to hold a floor
    return Object.fromEntries(
      Object.entries(JSON.parse(text)).filter(
        ([name]) =>
          name === "web" || existsSync(path.join(root, "crates", name)),
      ),
    );
  } catch {
    return {};
  }
}

function main() {
  for (const f of [rustFile, webFile]) {
    if (!existsSync(f)) {
      console.error(
        `coverage: ${path.relative(root, f)} missing; run scripts/coverage.sh`,
      );
      process.exit(1);
    }
  }
  const measured = rustByCrate(JSON.parse(readFileSync(rustFile, "utf8")));
  const web = JSON.parse(readFileSync(webFile, "utf8")).total.lines;
  measured.web = { covered: web.covered, total: web.total };
  const floors = existsSync(floorFile)
    ? JSON.parse(readFileSync(floorFile, "utf8"))
    : {};

  for (const [name, n] of Object.entries(measured)) {
    const p = pct(n).toFixed(1).padStart(5);
    console.log(
      `coverage: ${name.padEnd(9)} ${p}%  ${n.covered}/${n.total} lines  (floor ${floors[name] ?? MIN})`,
    );
  }
  const errors = judge(measured, floors, mainFloors());
  if (errors.length) {
    for (const e of errors) console.error(`coverage: ${e}`);
    process.exit(1);
  }
  const next = raise(measured, floors);
  if (JSON.stringify(next) !== JSON.stringify(floors)) {
    writeFileSync(floorFile, `${JSON.stringify(next, null, 2)}\n`);
    console.log(
      "coverage: raised floors in scripts/coverage-floor.json; commit it",
    );
  }
  console.log("coverage: ok");
}

if (process.argv[1] === import.meta.filename) main();
