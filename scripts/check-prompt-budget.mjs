// The fixed-prompt budget only goes down. scripts/prompt-budget.json holds the
// most tokens the fixed text every Bot reads every turn may take (the system
// prompt and the tool list, by the project's own estimate); the tests
// `the_fixed_prompt_of_a_new_bot_stays_under_its_budget` (crates/agent) and
// `the_length_bar_reports_percent_and_limits` (crates/server) measure it.
// Here: no number may be higher than on main, and none may disappear. The one way up is the person's
// own decision, written in the file as `raises: [{key, from, to, on, by, why}]` (from main's number to
// the new one); the record stays, entry by entry.
//   node scripts/check-prompt-budget.mjs
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "..");
const FILE = "scripts/prompt-budget.json";

/** Problems with the budget against main's. */
export function judge(budget, mainBudget) {
  const errors = [];
  const raises = Array.isArray(budget.raises) ? budget.raises : [];
  for (const r of raises) {
    if (!r || !r.key || !Number.isInteger(r.from) || !Number.isInteger(r.to) || !r.on || !r.by || !r.why)
      errors.push(`raises: every entry needs key, from, to, on, by and why (${JSON.stringify(r)})`);
  }
  for (const [key, v] of Object.entries(budget)) {
    if (key === "raises") continue;
    if (!Number.isInteger(v) || v <= 0) errors.push(`${key}: ${v} is not a positive whole number`);
  }
  for (const [key, v] of Object.entries(mainBudget)) {
    if (key === "raises") {
      // the record of past raises is kept: none may be taken out or changed
      const kept = JSON.stringify(raises.slice(0, v.length)) === JSON.stringify(v);
      if (!kept) errors.push("raises: the entries main has were removed or changed");
      continue;
    }
    if (!(key in budget)) errors.push(`${key}: removed (main has ${v})`);
    else if (budget[key] > v) {
      // above main only with the person's decision written down: from main's number to this one
      const said = raises.some((r) => r.key === key && r.from === v && r.to === budget[key]);
      if (!said) errors.push(`${key}: ${budget[key]} is above main's ${v}`);
    }
  }
  return errors;
}

function mainBudget() {
  try {
    const text = execFileSync("git", ["show", `main:${FILE}`], {
      cwd: root,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
    });
    return JSON.parse(text);
  } catch {
    return {};
  }
}

function main() {
  const budget = JSON.parse(readFileSync(path.join(root, FILE), "utf8"));
  const errors = judge(budget, mainBudget());
  if (errors.length) {
    for (const e of errors) console.error(`prompt budget: ${e}`);
    console.error(
      `prompt budget: shorten the prompt text instead; the budget only goes down, unless the person decided a raise and it is recorded in "raises" (${FILE})`,
    );
    process.exit(1);
  }
}

if (process.argv[1] === import.meta.filename) main();
