// Rejects new hard-coded border-radius px values and hex colours in web/src.
// New UI uses the tokens in src/theme/theme.css (--r1..--r3, --st-*, ...) and
// the shared components in src/ui/. Files that still carry old values are
// listed with their current counts in scripts/ui-token-allow.json: a count may
// only go down. Never counted: src/theme/ (the tokens themselves), src/avatar/
// and src/ui/brand/ (pixel art and brand marks need raw colours), *.test.* and *.testutil.* (test data).
//   node scripts/check-ui-tokens.mjs          check
//   node scripts/check-ui-tokens.mjs --print  print the counts (to refresh the list after cleaning up)
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";

const src = path.resolve(import.meta.dirname, "../src");
const allowFile = path.resolve(import.meta.dirname, "ui-token-allow.json");
const SKIP = ["theme/", "avatar/", "ui/brand/"];

function* files(dir) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) yield* files(p);
    else if (/\.(css|tsx?)$/.test(e.name) && !/\.test(util)?\./.test(e.name))
      yield p;
  }
}

function count(text, css) {
  const hex = css
    ? /(?<![\w&])#[0-9a-fA-F]{3,8}\b/g
    : /["'`]#[0-9a-fA-F]{3,8}["'`]/g;
  const radius = css
    ? /border-radius:\s*\d+(\.\d+)?px/g
    : /borderRadius:\s*["']?\d+/g;
  return {
    hex: (text.match(hex) ?? []).length,
    radius: (text.match(radius) ?? []).length,
  };
}

const found = {};
for (const f of files(src)) {
  const rel = path.relative(src, f).split(path.sep).join("/");
  if (SKIP.some((s) => rel.startsWith(s))) continue;
  const c = count(readFileSync(f, "utf8"), f.endsWith(".css"));
  if (c.hex || c.radius) found[rel] = c;
}

if (process.argv.includes("--print")) {
  console.log(JSON.stringify(found, null, 2));
  process.exit(0);
}

const allow = JSON.parse(readFileSync(allowFile, "utf8"));
let bad = false;
for (const [rel, c] of Object.entries(found)) {
  const a = allow[rel] ?? { hex: 0, radius: 0 };
  for (const k of ["hex", "radius"]) {
    if (c[k] > (a[k] ?? 0)) {
      bad = true;
      const what = k === "hex" ? "hex colour" : "border-radius px";
      console.error(
        `${rel}: ${c[k]} hard-coded ${what} (allowed ${a[k] ?? 0}); use the theme tokens`,
      );
    }
  }
}
process.exit(bad ? 1 : 0);
