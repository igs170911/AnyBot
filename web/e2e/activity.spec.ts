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

test("usage tab reports prompt cache hit rate and sends stable prompt_cache_key", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const svc = await loopService((s) =>
    s.results === 0
      ? { call: [{ name: "now", args: {} }], say: "查一下。" }
      : {
          say: "查完了。",
          usage: {
            prompt_tokens: 4000,
            completion_tokens: 120,
            cached_tokens: 3000,
          },
        },
  );
  await login(context);
  const bot = await loopBot(context, "快取測試Bot", svc);
  const { prices } = (await (
    await context.request.get("/api/usage/prices")
  ).json()) as { prices: { provider_id: number; name: string }[] };
  const service = prices.find((p) => p.name === "快取測試Bot服務")?.provider_id;
  const priced = await context.request.put(`/api/usage/prices/${service}`, {
    data: { price_in: 1000, price_out: 2000 },
  });
  expect(priced.ok()).toBeTruthy();
  await page.goto(`/#/chat/${bot}`);
  await page.getByLabel("訊息").fill("現在幾點");
  await page.getByLabel("訊息").press("Enter");
  await expect(page.locator(".reply .text").last()).toContainText("查完了");

  expect(svc.seen.length).toBeGreaterThanOrEqual(2);
  expect(svc.seen[0]?.cacheKey).toMatch(/^anybot-s-\d+/);
  expect(svc.seen[1]?.cacheKey).toBe(svc.seen[0]?.cacheKey);

  await page.goto("/#/activity");
  await page.getByRole("radio", { name: "用量" }).click();
  await expect(page.getByTestId("us-cache")).not.toHaveText("—");
  const row = page.locator(".us-table tbody tr", { hasText: "快取測試Bot" });
  await expect(row).toContainText("75% (3.0k)");
  // what was read from the cache has a price too (half the input price for this kind of service)
  await expect(row).toContainText("$2.74");
  await expect(
    page.getByRole("columnheader", { name: "費用（估算）" }),
  ).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/usage-cache-desktop.png` });

  await page.setViewportSize({ width: 390, height: 844 });
  await expect(page.getByTestId("us-cache")).toBeVisible();
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth > window.innerWidth,
  );
  expect(overflow).toBe(false);
  await page.screenshot({ path: `${SCREENS}/usage-cache-phone.png` });
  await svc.stop();
});
