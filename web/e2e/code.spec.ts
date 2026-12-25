import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { answerNow, login, SCREENS } from "./helpers";
import { loopBot, loopService, type Seen } from "./loopHelpers";

/** 「寫程式」: open a project folder, have a bug in it fixed and tested, and go on from there. */

const DIR = path.resolve(import.meta.dirname, "../../target/e2e-code");
const APP = path.join(DIR, "calc-app");
const BAD = "export const add = (a, b) => a - b;\n";

test.beforeEach(() => {
  rmSync(DIR, { recursive: true, force: true });
  mkdirSync(path.join(APP, "src"), { recursive: true });
  writeFileSync(path.join(APP, "AGENTS.md"), "RULE-ONE: 測試用 node 跑\n");
  writeFileSync(path.join(APP, "CLAUDE.md"), "@AGENTS.md\nRULE-TWO\n");
  writeFileSync(
    path.join(APP, "package.json"),
    '{ "private": true, "scripts": { "test": "node --test src/add.test.mjs" } }',
  );
  writeFileSync(path.join(APP, "src/add.mjs"), BAD);
  writeFileSync(
    path.join(APP, "src/add.test.mjs"),
    'import test from "node:test";\nimport assert from "node:assert";\nimport { add } from "./add.mjs";\ntest("add", () => assert.equal(add(2, 3), 5));\n',
  );
});

test.afterAll(() => rmSync(DIR, { recursive: true, force: true }));

/** Reads the file, fixes it, runs the test and says what came of it. */
const fixes = (s: Seen) => {
  if (s.results === 0)
    return { call: [{ name: "read_file", args: { path: "src/add.mjs" } }] };
  if (s.results === 1)
    return {
      call: [
        {
          name: "edit_file",
          args: { path: "src/add.mjs", old_text: "a - b", new_text: "a + b" },
        },
      ],
    };
  if (s.results === 2)
    return {
      call: [{ name: "shell", args: { command: "npm test" } }],
    };
  return {
    say: `add 用了減號，改成加號了（src/add.mjs:1）。${/pass 1/.test(s.toolOut) ? "測試 1 個通過。" : "測試沒過。"}`,
  };
};

const shot = (page: Page, name: string) =>
  page.screenshot({
    path: path.join(SCREENS, `${name}.png`),
    animations: "disabled",
  });

async function noSideways(page: Page) {
  const over = await page.evaluate(
    () => document.documentElement.scrollWidth - window.innerWidth,
  );
  expect(over).toBeLessThanOrEqual(0);
}

test("a project opens, the bug in it is fixed and tested there, and the next chat stays in it", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);
  const svc = await loopService(fixes);
  const bot = await loopBot(context, "工程師", svc);
  try {
    await page.goto("/#/code");
    await expect(page.getByRole("heading", { name: "寫程式" })).toBeVisible();
    await shot(page, "code-empty");
    await page.getByRole("button", { name: "開專案" }).click();
    const dialog = page.getByRole("dialog");
    await dialog.getByRole("textbox").fill(DIR);
    await dialog.getByRole("button", { name: "calc-app" }).click();
    await expect(dialog.getByRole("textbox")).toHaveValue(APP);
    await dialog.getByRole("button", { name: "交給誰" }).click();
    await page.getByRole("option", { name: "工程師" }).click();
    await expect(dialog.getByRole("checkbox")).toBeChecked();
    await shot(page, "code-open");
    await dialog.getByRole("button", { name: "開始" }).click();
    await expect(page).toHaveURL(new RegExp(`#/chat/${bot}/\\d+$`));
    await expect(page.locator(".chat-project")).toHaveText("calc-app");
    await expect(
      page.getByRole("button", { name: "跑一次測試，把壞掉的修好" }),
    ).toBeVisible();
    await shot(page, "code-new");

    await page.locator(".composer textarea").fill("add 算錯了，幫我修好");
    await page.keyboard.press("Enter");
    // nothing is asked on the way: the folder is the project's, and it may work there
    await expect(answerNow(page)).toContainText("測試 1 個通過");
    expect(readFileSync(path.join(APP, "src/add.mjs"), "utf8")).toBe(
      BAD.replace("a - b", "a + b"),
    );
    const system = svc.seen[0].system;
    expect(system).toContain(APP);
    expect(system.match(/RULE-ONE/g)).toHaveLength(1);
    expect(system).toContain("RULE-TWO");
    // the file it changed opens from the project
    const card = page.locator(".fc[data-edited]").first();
    await card.locator(".fc-open").click();
    await expect(page.locator(".fv, [role=dialog]").first()).toContainText(
      "a + b",
    );
    await page.keyboard.press("Escape");
    await shot(page, "code-chat");

    const first = page.url();
    await page.keyboard.press("Control+n");
    await expect(page).not.toHaveURL(first);
    await expect(page.locator(".chat-project")).toHaveText("calc-app");

    await page.goto("/#/code");
    const project = page.locator("section", { hasText: "calc-app" });
    await expect(project.locator(".ui-list-row")).toHaveCount(2);
    await shot(page, "code-page");
    await project.getByRole("link").first().click();
    await expect(page.locator(".chat-project")).toHaveText("calc-app");

    await page.setViewportSize({ width: 390, height: 844 });
    await expect(page.locator(".chat-project")).toBeVisible();
    await noSideways(page);
    await shot(page, "code-chat-phone");
    await page.goto("/#/code");
    await expect(project.first()).toBeVisible();
    await noSideways(page);
    await shot(page, "code-page-phone");
    await page.getByRole("button", { name: "開專案" }).click();
    await expect(page.getByRole("dialog").getByText("上一層")).toBeVisible();
    await noSideways(page);
    await shot(page, "code-open-phone");
  } finally {
    await svc.stop();
    await context.request.delete(`/api/bots/${bot}`);
  }
});
