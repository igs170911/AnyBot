import assert from "node:assert/strict";
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import test from "node:test";
import { checkWebRules } from "./check-web-rules.mjs";

const tmpRoot = path.resolve(import.meta.dirname, "../target/tmp/check-web-rules-test");

function setup(files) {
  rmSync(tmpRoot, { recursive: true, force: true });
  for (const [rel, content] of Object.entries(files)) {
    const full = path.join(tmpRoot, rel);
    mkdirSync(path.dirname(full), { recursive: true });
    writeFileSync(full, content, "utf8");
  }
}

test("passes on clean package.json, clipboard.ts, intra-feature imports, and lib/ fetch", () => {
  setup({
    "web/package.json": JSON.stringify({
      dependencies: { react: "19.3.1" },
      devDependencies: { vitest: "5.1.1" },
    }),
    "web/src/lib/clipboard.ts": "export const copyText = (s: string) => navigator.clipboard.writeText(s);\n",
    "web/src/lib/api.ts": "export const ping = () => fetch('/api/ping');\n",
    "web/src/features/manage/bots/BotPage.tsx": 'import { x } from "../gate/RulesPanel";\nexport const n = x;\n',
    "web/src/features/chat/Chat.test.tsx": "fetch('/x'); navigator.clipboard.writeText('a');\n",
  });
  assert.deepEqual(checkWebRules(tmpRoot), []);
  rmSync(tmpRoot, { recursive: true, force: true });
});

test("catches loose versions, navigator.clipboard, cross-feature imports, and direct fetch in features/", () => {
  setup({
    "web/package.json": JSON.stringify({
      dependencies: { react: "^19.3.1" },
      devDependencies: { vitest: "~5.1.1" },
    }),
    "web/src/features/chat/View.tsx": [
      'import { helper } from "../now/moves";',
      "export async function run() {",
      "  await navigator.clipboard.writeText(String(helper));",
      "  return fetch('/api/x');",
      "}",
    ].join("\n"),
  });
  const errors = checkWebRules(tmpRoot);
  assert.equal(errors.length, 5);
  assert.match(errors.join("\n"), /dependencies\.react="\^19\.3\.1"/);
  assert.match(errors.join("\n"), /devDependencies\.vitest="~5\.1\.1"/);
  assert.match(errors.join("\n"), /use copyText\(\)/);
  assert.match(errors.join("\n"), /calling fetch\(\) directly in features\//);
  assert.match(errors.join("\n"), /cross-feature import "\.\.\/now\/moves" \(chat -> now\)/);
  rmSync(tmpRoot, { recursive: true, force: true });
});
