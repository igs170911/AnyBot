// The UI rules of docs/UI.md 第十節: no hard-coded colours, radii, font sizes,
// weights or spacing; no native form elements in features/; every routed page
// uses ui/Page; every ui/ component is on #/design. Files that still break a
// rule are listed with their counts in scripts/ui-allow.json: a count may only
// go down, and a new file allows nothing. The counting is in checkUi.mjs.
//   node scripts/check-ui.mjs          check
//   node scripts/check-ui.mjs --print  print the counts (to refresh the list after cleaning up)
import { readFileSync } from "node:fs";
import path from "node:path";
import { collect, compare } from "./checkUi.mjs";

const src = path.resolve(import.meta.dirname, "../src");
const found = collect(src);

if (process.argv.includes("--print")) {
  console.log(JSON.stringify(found, null, 2));
  process.exit(0);
}

const allow = JSON.parse(
  readFileSync(path.resolve(import.meta.dirname, "ui-allow.json"), "utf8"),
);
const problems = compare(found, allow);
for (const p of problems) console.error(p);
process.exit(problems.length ? 1 : 0);
