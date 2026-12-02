import { readFileSync } from "node:fs";
import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";

/** The task page's search reaches every event, and its export gives the same tasks as JSON. */

const once = (s: { results: number }): Move =>
  s.results === 0
    ? { call: [{ name: "now", args: {} }], say: "我來看看。" }
    : { say: "現在是下午了。" };

async function ask(page: Page) {
  await page.getByLabel("訊息").fill("現在幾點");
  await page.getByLabel("訊息").press("Enter");
  await expect(page.locator(".reply .text").last()).toContainText("下午");
}

// NFR-loop-6
test("search finds words inside a task's events and export keeps the filters", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const svc = await loopService(once);
  await login(context);
  const bot = await loopBot(context, "查詢Bot", svc);
  await page.goto(`/#/chat/${bot}`);
  await ask(page);

  await page.goto("/#/activity");
  const rows = page.locator(".tk").filter({ hasText: "查詢Bot" });
  await expect(rows).toHaveCount(1);
  const search = page.getByRole("searchbox", { name: "搜尋全部事件" });
  // "now" is the tool's name: it is in no message, only in an event of the task
  await search.fill("now");
  await expect(rows).toHaveCount(1);
  await page.screenshot({ path: `${SCREENS}/activity-search.png` });
  await search.fill("no-such-word");
  await expect(rows).toHaveCount(0);

  await search.fill("now");
  await expect(rows).toHaveCount(1);
  const [dl] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("link", { name: "匯出成 JSON" }).click(),
  ]);
  const saved = JSON.parse(readFileSync((await dl.path()) ?? "", "utf8"));
  expect(saved.tasks.length).toBeGreaterThanOrEqual(1);
  const mine = saved.tasks.find((t: { bot_id: number }) => t.bot_id === bot);
  expect(mine.text).toBe("現在幾點");
  expect(mine.step_list[0].name).toBe("now");
  await svc.stop();
});

test("the task page filters and export fit a phone", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  const svc = await loopService(once);
  await login(context);
  const bot = await loopBot(context, "手機查詢", svc);
  await page.goto(`/#/chat/${bot}`);
  await ask(page);
  await page.goto("/#/activity");
  await expect(page.locator(".tk").first()).toBeVisible();
  await expect(page.getByRole("link", { name: "匯出成 JSON" })).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/activity-phone.png` });
  await svc.stop();
});
