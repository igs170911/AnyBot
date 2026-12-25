import { execFileSync } from "node:child_process";
import {
  existsSync,
  mkdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { answerNow, login, SCREENS } from "./helpers";
import { loopBot, loopService, type Seen } from "./loopHelpers";

/** 「寫程式」 with git: two bugs of one project mended at the same time, each a pull request of its own. */

const DIR = path.resolve(import.meta.dirname, "../../target/e2e-code-pull");
const APP = path.join(DIR, "shop");
const THERE = path.join(DIR, "there.git");
const URL = "https://github.com/e2e/shop.git";

const git = (cwd: string, ...args: string[]) =>
  execFileSync("git", args, { cwd, encoding: "utf8" }).trim();

test.beforeEach(() => {
  rmSync(DIR, { recursive: true, force: true });
  mkdirSync(APP, { recursive: true });
  writeFileSync(
    path.join(APP, "add.mjs"),
    "export const add = (a, b) => a - b;\n",
  );
  writeFileSync(
    path.join(APP, "tax.mjs"),
    "export const tax = (n) => n * 0.5;\n",
  );
  writeFileSync(
    path.join(APP, "package.json"),
    '{ "private": true, "scripts": { "test": "node --check add.mjs && node --check tax.mjs" } }',
  );
  git(APP, "init", "-q", "-b", "main");
  git(APP, "config", "user.name", "Tester");
  git(APP, "config", "user.email", "tester@example.com");
  git(APP, "add", ".");
  git(APP, "commit", "-qm", "first");
  git(DIR, "clone", "-q", "--bare", "shop", "there.git");
  // GitHub by name, the folder beside it in truth
  git(APP, "config", `url.${THERE}.insteadOf`, URL);
  git(APP, "remote", "add", "origin", URL);
  git(APP, "fetch", "-q", "origin");
});
test.afterAll(() => rmSync(DIR, { recursive: true, force: true }));

const mends = (s: Seen) => {
  const [file, old_text, new_text] = s.user.includes("稅")
    ? ["tax.mjs", "0.5", "0.05"]
    : ["add.mjs", "a - b", "a + b"];
  if (s.results === 0)
    return { call: [{ name: "read_file", args: { path: file } }] };
  if (s.results === 1)
    return {
      call: [{ name: "edit_file", args: { path: file, old_text, new_text } }],
    };
  if (s.results === 2)
    return { call: [{ name: "shell", args: { command: "npm test" } }] };
  return { say: `${file} 修好了，測試通過。` };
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

// INV-work-6
test("two bugs of one project are mended side by side and become two clean pull requests", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);
  const svc = await loopService(mends);
  const bot = await loopBot(context, "工程師", svc);
  const copies: string[] = [];
  try {
    const may = await context.request.put("/api/gate/capabilities", {
      data: { bot, capability: "files", level: "develop" },
    });
    expect(may.ok()).toBe(true);
    const first = await context.request.post(`/api/bots/${bot}/threads`, {
      data: { project: APP },
    });
    expect(first.ok()).toBe(true);
    // the person is in the middle of something in the project's own folder
    writeFileSync(path.join(APP, "notes.txt"), "mine\n");

    const chats: string[] = [];
    for (const ask of ["add 算錯了，修好", "稅率打錯了，修好"]) {
      await page.goto("/#/code");
      const project = page.locator("section", { hasText: APP });
      await project.getByRole("button", { name: "另開一份" }).click();
      await expect(page).toHaveURL(new RegExp(`#/chat/${bot}/\\d+$`));
      await expect(page.locator(".chat-project")).toHaveText(/^shop-\d+$/);
      const url = page.url();
      const id = url.split("/").pop();
      const t = await context.request.get(`/api/threads/${id}`);
      const title = ask.replace("，修好", "");
      await context.request.put(`/api/threads/${id}`, { data: { title } });
      copies.push(((await t.json()) as { project: string }).project);
      chats.push(url);
      await page.locator(".composer textarea").fill(ask);
      await page.keyboard.press("Enter");
    }
    const drawer = page.getByRole("complementary", { name: "改動" });
    for (const [i, url] of chats.entries()) {
      await page.goto(url);
      await expect(answerNow(page)).toContainText("修好了");
      await page.locator(".changes-btn").click();
      await expect(drawer.getByText("自己的一份")).toBeVisible();
      await expect(drawer.getByText(i ? "n * 0.05" : "a + b")).toBeVisible();
      if (i === 0) await shot(page, "code-pull-changes");
      await drawer.getByRole("button", { name: "commit" }).click();
      const dialog = page.getByRole("dialog");
      await expect(dialog.getByRole("checkbox")).toHaveCount(1);
      await dialog.getByRole("textbox").fill(i ? "修正稅率" : "修正加法");
      if (i === 0) await shot(page, "code-pull-commit");
      await dialog.getByRole("button", { name: "commit" }).click();
      await expect(dialog).toHaveCount(0);
      await drawer.getByRole("button", { name: "開 PR" }).click();
      await expect(dialog.getByLabel("標題")).toHaveValue(
        i ? "修正稅率" : "修正加法",
      );
      if (i === 0) await shot(page, "code-pull-dialog");
      await dialog.getByRole("button", { name: "開 PR" }).click();
      await expect(drawer.getByText("檢查都通過")).toBeVisible();
      await expect(drawer.getByRole("button", { name: "推上" })).toHaveCount(0);
      await expect(
        drawer.getByRole("link", { name: /^PR #\d+$/ }),
      ).toBeVisible();
      if (i === 0) await shot(page, "code-pull-done");
    }

    // each branch holds its own fix and nothing else; main and the person's folder are as before
    const held = copies.map((_, i) => {
      const branch = git(copies[i], "symbolic-ref", "--short", "HEAD");
      return git(THERE, "log", "--format=%s", "--name-only", `main..${branch}`);
    });
    expect(held).toEqual(["修正加法\n\nadd.mjs", "修正稅率\n\ntax.mjs"]);
    expect(git(THERE, "log", "--format=%s", "main")).toBe("first");
    expect(readFileSync(path.join(APP, "add.mjs"), "utf8")).toContain("a - b");
    expect(git(APP, "status", "--porcelain")).toBe("?? notes.txt");

    await page.goto("/#/code");
    const rows = page.locator("section", { hasText: APP });
    await expect(rows.locator(".ui-list-row")).toHaveCount(3);
    await expect(rows.getByText("自己的一份")).toHaveCount(2);
    await shot(page, "code-pull-page");
    await page.getByRole("button", { name: "開專案" }).click();
    const box = page.getByRole("dialog").getByRole("textbox");
    await box.fill("https://github.com/e2e/shop");
    await expect(
      page.getByRole("button", { name: "抓下來並開始" }),
    ).toBeEnabled();
    await shot(page, "code-pull-address");
    await page.keyboard.press("Escape");

    await page.setViewportSize({ width: 390, height: 844 });
    await noSideways(page);
    await shot(page, "code-pull-page-phone");
    await page.goto(chats[0]);
    await page.locator(".changes-btn").click();
    await expect(drawer.getByText("檢查都通過")).toBeVisible();
    await noSideways(page);
    await shot(page, "code-pull-done-phone");
  } finally {
    await svc.stop();
    await context.request.delete(`/api/bots/${bot}`);
    // they are in the home folder, where the server puts them
    for (const dir of copies)
      if (/worktrees[\\/]shop-\d+$/.test(dir) && existsSync(dir))
        rmSync(dir, { recursive: true, force: true });
  }
});
