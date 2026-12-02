import { copyFileSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { type Browser, expect, test } from "@playwright/test";
import { login, SCREENS, startServer } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";

/** Output files, second part: the spreadsheet preview and the chat's file drawer. */

const ROOT = path.resolve(import.meta.dirname, "../..");
const DIR = path.join(ROOT, "target/e2e-outputs-more-data");
const WORK = path.join(ROOT, "target/e2e-outputs-more-work");
const FIXTURES = path.join(ROOT, "crates/server/tests/fixtures");

const script = (s: { results: number }): Move => {
  if (s.results === 0)
    return {
      call: [
        { name: "send_file", args: { path: "book.xlsx" } },
        { name: "send_file", args: { path: "big.xlsx" } },
        { name: "send_file", args: { path: "report.md" } },
      ],
    };
  return { say: "三個檔案都放進聊天了。" };
};

async function setup(browser: Browser) {
  rmSync(DIR, { recursive: true, force: true });
  rmSync(WORK, { recursive: true, force: true });
  mkdirSync(DIR, { recursive: true });
  mkdirSync(WORK, { recursive: true });
  writeFileSync(`${DIR}/master.key`, "cd".repeat(32), { mode: 0o600 });
  for (const f of ["book.xlsx", "big.xlsx"])
    copyFileSync(path.join(FIXTURES, f), path.join(WORK, f));
  writeFileSync(path.join(WORK, "report.md"), "# 週報\n");
  const server = await startServer(DIR);
  const svc = await loopService((s): Move => script(s));
  const context = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  await context.addInitScript(() =>
    localStorage.setItem("anybot.tips.seen", JSON.stringify(["reply", "send"])),
  );
  await login(context);
  const bot = await loopBot(context, "表格Bot", svc, {
    "bot.tools.files": true,
    "bot.work_dir": WORK,
    "bot.permission_mode": "allow_all",
  });
  return { server, svc, context, bot };
}

test("an Excel file previews as a table with a tab for each sheet", async ({
  browser,
}) => {
  test.setTimeout(120_000);
  const { server, svc, context, bot } = await setup(browser);
  try {
    const page = await context.newPage();
    await page.goto(`/#/chat/${bot}`);
    await page.getByLabel("訊息").fill("把表格給我");
    await page.getByLabel("訊息").press("Enter");
    await expect(page.locator(".fc")).toHaveCount(3);
    const cards = page.locator(".fc");
    await cards.first().getByRole("button", { name: "book.xlsx" }).click();
    const dialog = page.getByRole("dialog", { name: "book.xlsx" });
    await expect(dialog.locator("td", { hasText: "apple" })).toBeVisible();
    await expect(dialog.locator("th", { hasText: "qty" })).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/excel-preview.png` });
    await dialog.getByLabel("Notes").check({ force: true });
    await expect(dialog.getByText("hello")).toBeVisible();
    await dialog.getByRole("button", { name: "關閉" }).click();
    // a big sheet is cut, and the preview says so
    await cards.nth(1).getByRole("button", { name: "big.xlsx" }).click();
    const big = page.getByRole("dialog", { name: "big.xlsx" });
    await expect(big).toContainText("700 列");
    await expect(big.locator("tbody tr")).toHaveCount(499);
    await page.screenshot({ path: `${SCREENS}/excel-preview-big.png` });
  } finally {
    await svc.stop();
    await server.stop();
  }
});
