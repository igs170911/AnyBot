import { expect, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";

/** Interactive Pages library: FilterBar, pin primary action, and confirmed delete. */
test("pages library filters by bot and pinned, and confirms before deleting", async ({
  page,
  context,
}) => {
  await login(context);
  const botRes = await context.request.post("/api/bots", {
    data: { name: "PagesE2E" },
  });
  expect(botRes.ok()).toBeTruthy();
  const bot = (await botRes.json()) as { id: number };
  const createdIds: string[] = [];

  try {
    const p1Res = await context.request.post("/api/pages", {
      data: {
        title: "季度業績儀表板",
        summary: "每月關鍵指標總覽",
        code: '<ab-card title="KPI">42</ab-card>',
        bot_id: bot.id,
      },
    });
    expect(p1Res.ok()).toBeTruthy();
    const p1 = (await p1Res.json()) as { id: string };
    createdIds.push(p1.id);

    const p2Res = await context.request.post("/api/pages", {
      data: {
        title: "專案進度筆記",
        summary: "本週重點整理",
        code: "<p>Notes</p>",
      },
    });
    expect(p2Res.ok()).toBeTruthy();
    const p2 = (await p2Res.json()) as { id: string };
    createdIds.push(p2.id);

    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto("/#/pages");
    await expect(page.getByText("季度業績儀表板")).toBeVisible();
    await expect(page.getByText("專案進度筆記")).toBeVisible();

    // Pin the first page via RowActions primary button
    await page
      .locator(".pages-list > *", { hasText: "季度業績儀表板" })
      .getByLabel("釘選")
      .click();
    await expect(page.getByLabel("取消釘選")).toHaveCount(1);
    await page.screenshot({ path: `${SCREENS}/pages-library-1440.png` });

    // Filter to pinned only
    await page.getByLabel("顯示範圍").click();
    await page.getByRole("option", { name: "已釘選" }).click();
    await expect(page.getByText("季度業績儀表板")).toBeVisible();
    await expect(page.getByText("專案進度筆記")).toHaveCount(0);

    // Filter by Bot
    await page.getByLabel("依 Bot 篩選").click();
    await page.getByRole("option", { name: "PagesE2E" }).click();
    await expect(page.getByText("季度業績儀表板")).toBeVisible();

    // Open more menu -> delete -> confirmation dialog
    await page.getByLabel("更多").click();
    await page.getByRole("menuitem", { name: "刪除" }).click();
    const dialog = page.getByRole("dialog", { name: "刪除頁面" });
    await expect(dialog).toBeVisible();
    await page.screenshot({
      path: `${SCREENS}/pages-delete-dialog-1440.png`,
      animations: "disabled",
    });

    // Cancel preserves the page
    await dialog.getByRole("button", { name: "取消" }).click();
    await expect(dialog).toHaveCount(0);
    await expect(page.getByText("季度業績儀表板")).toBeVisible();

    // Phone layout check (390x844, no horizontal overflow)
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(page.getByText("季度業績儀表板")).toBeVisible();
    const overflow = await page.evaluate(
      () =>
        document.documentElement.scrollWidth >
        document.documentElement.clientWidth,
    );
    expect(overflow).toBe(false);
    await page.screenshot({ path: `${SCREENS}/pages-library-390.png` });

    // Confirm delete removes the page
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.getByLabel("更多").click();
    await page.getByRole("menuitem", { name: "刪除" }).click();
    await page
      .getByRole("dialog", { name: "刪除頁面" })
      .getByRole("button", { name: "刪除" })
      .click();
    await expect(page.getByText("沒有符合條件的頁面")).toBeVisible();
  } finally {
    for (const id of createdIds) {
      await context.request.delete(`/api/pages/${id}`).catch(() => undefined);
    }
    await context.request
      .delete(`/api/bots/${bot.id}?hard=1`)
      .catch(() => undefined);
  }
});
