import { mkdirSync } from "node:fs";
import path from "node:path";
import { expect, test } from "@playwright/test";
import { expand, menu } from "./expandHelpers";
import { login, pick, SCREENS } from "./helpers";

/** 自動化 › 日程 with several Bots: only one Bot's schedules, on the desktop and on a phone. */

const DIR = path.join(SCREENS, "schedule");
const LABEL = "看哪個 Bot";

/** What this spec made, removed after it. */
const made: string[] = [];
test.afterEach(async ({ context }) => {
  for (const url of made.splice(0).reverse()) await context.request.delete(url);
});

test("the calendar shows one Bot's schedules", async ({ page, context }) => {
  mkdirSync(DIR, { recursive: true });
  await login(context);
  const create = async (url: string, data: object) => {
    const r = await context.request.post(url, { data });
    expect(r.ok(), await r.text()).toBeTruthy();
    const { id } = (await r.json()) as { id: number };
    made.push(`${url}/${id}`);
    return id;
  };
  const daily = async (name: string, time: string, bots: number[]) =>
    create("/api/flows", {
      name,
      graph: {
        nodes: [
          {
            id: 1,
            type: "trigger",
            on: "schedule",
            rule: { freq: "days", time },
          },
          ...bots.map((bot, i) => ({
            id: i + 2,
            type: "bot",
            bot,
            task: name,
          })),
        ],
        edges: bots.map((_, i) => ({ from: i + 1, to: i + 2 })),
      },
    });
  const news = await create("/api/bots", { name: "新聞助理" });
  const writer = await create("/api/bots", { name: "週報寫手" });
  await daily("找今天的新聞", "23:40", [news]);
  await daily("寫工作日誌", "23:45", [writer]);
  // the writer only takes over in the second card
  await daily("新聞寫成短文", "23:50", [news, writer]);

  const chips = (name: string) =>
    page.locator(".ev-planned", { hasText: name });
  for (const [tag, width, height] of [
    ["desktop", 1440, 900],
    ["phone", 390, 844],
  ] as const) {
    await page.setViewportSize({ width, height });
    await page.goto("/#/schedule");
    await page.reload();
    await expect(chips("找今天的新聞").first()).toBeVisible();
    await page.screenshot({ path: `${DIR}/bots-all-${width}.png` });
    const opener = page.getByRole("button", { name: LABEL, exact: true });
    await opener.click();
    await expand(page, `${tag}-schedule-bots`, menu(page), opener);
    await page.keyboard.press("Escape");
    await pick(page, LABEL, "週報寫手");
    await expect(page.getByText("找今天的新聞")).toHaveCount(0);
    // its face is as small as a line of text
    expect((await opener.boundingBox())?.height).toBeLessThanOrEqual(48);
    await expect(chips("寫工作日誌").first()).toBeVisible();
    await expect(chips("新聞寫成短文").first()).toBeVisible();
    await page.screenshot({ path: `${DIR}/bots-one-${width}.png` });
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth),
    ).toBeLessThanOrEqual(width);
  }
});
