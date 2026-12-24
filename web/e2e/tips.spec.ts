import { expect, type Page, test } from "@playwright/test";
import { fakeService, login, makeBot, SCREENS } from "./helpers";

/** Whether a press in the middle of the tip `id` is the tip's. */
const onTop = (page: Page, id: string) =>
  page.locator(`[data-tip="${id}"]`).evaluate((tip) => {
    const r = tip.getBoundingClientRect();
    return tip.contains(
      document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2),
    );
  });

test("first_use_tips_show_once", async ({ page, context }) => {
  try {
    await login(context);
    const id = await makeBot(context, "提示用", ["husky"]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(`/#/chat/${id}`);
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
    await page.getByLabel("訊息").fill("晚餐怎麼辦？請用一句話回");
    await page.getByLabel("訊息").press("Enter");
    const reply = page.locator(".msg-row:not(.user)").first();
    await expect(reply.locator(".reply .text")).not.toHaveText("", {
      timeout: 60_000,
    });

    await reply.hover();
    const tip = page.locator('[data-tip="reply"]');
    await expect(tip).toBeVisible();
    await expect(tip).toContainText("滑過回答就有這些");
    await expect(tip).toContainText("1／2");
    const b = await tip.boundingBox();
    // it stands in the empty space beside the answer, on no text
    const row = await reply.boundingBox();
    expect(b?.x ?? 0).toBeGreaterThanOrEqual((row?.x ?? 0) + (row?.width ?? 0));
    expect((b?.x ?? 0) + (b?.width ?? 0)).toBeLessThanOrEqual(1440 - 12);
    await page.waitForTimeout(400);
    await page.screenshot({ path: `${SCREENS}/tip-1.png` });
    await tip.getByRole("button", { name: "知道了" }).click();
    await expect(tip).toHaveCount(0);
    await reply.hover();
    await page.mouse.move(700, 500);
    await reply.hover();
    await expect(tip).toHaveCount(0);

    // next visit: the second tip, at the send arrow
    await page.reload();
    const second = page.locator('[data-tip="send"]');
    await expect(second).toBeVisible();
    await expect(second).toContainText("2／2");
    await page.waitForTimeout(400);
    await page.screenshot({ path: `${SCREENS}/tip-2.png` });
    await second.getByRole("button", { name: "知道了" }).click();
    await page.reload();
    await expect(page.getByLabel("訊息")).toBeVisible();
    await page.locator(".msg-row:not(.user)").first().hover();
    await page.waitForTimeout(1200);
    await expect(page.locator(".tip")).toHaveCount(0);
  } finally {
    // the model is the real husky: nothing to stop
  }
});

test("a tip never lies over a menu or a list the person opens", async ({
  browser,
  baseURL,
}) => {
  const ctx = await browser.newContext({
    baseURL,
    viewport: { width: 390, height: 844 },
    hasTouch: true,
    isMobile: true,
  });
  const svc = await fakeService();
  try {
    await login(ctx);
    const id = await makeBot(ctx, "長按提示", [svc]);
    const page = await ctx.newPage();
    await page.goto(`/#/chat/${id}`);
    await page.getByLabel("訊息").fill("你好");
    await page.getByRole("button", { name: "送出" }).click();
    const row = page.locator(".msg-row:not(.user)");
    await expect(row.locator(".reply .text")).toContainText("你好，這是回答");
    await row.hover();
    const tip = page.locator('[data-tip="reply"]');
    await expect(tip).toBeVisible();
    // what is under it can still be pressed (it came up over a page's own 送出 and took the press)
    expect(await onTop(page, "reply")).toBe(false);
    await row.dispatchEvent("pointerdown", {
      pointerType: "touch",
      clientX: 100,
      clientY: 200,
    });
    // a click lands only on what is on top
    await page
      .getByRole("menuitem", { name: "選取文字" })
      .click({ timeout: 5_000 });
    await expect(page.locator(".select-panel")).toBeVisible();
    // nor over the list of conversations: the tip that points at the box is under it
    await page.goto("/#/faces");
    await expect(page.locator(".top .ts-btn")).toHaveCount(0);
    await page.evaluate(() =>
      localStorage.setItem("anybot.tips.seen", JSON.stringify(["reply"])),
    );
    await page.goto(`/#/chat/${id}`);
    await page.reload();
    await expect(page.locator('[data-tip="send"]')).toBeVisible();
    await page.locator(".top .ts-btn").click();
    await expect(page.getByRole("dialog", { name: "切換對話" })).toBeVisible();
    // (told apart from the presses it lets through: here it takes them)
    await page
      .locator('[data-tip="send"]')
      .evaluate((e: HTMLElement) =>
        e.style.setProperty("pointer-events", "auto"),
      );
    expect(await onTop(page, "send")).toBe(false);
  } finally {
    await svc.stop();
    await ctx.close();
  }
});
