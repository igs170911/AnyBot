import { expect, test } from "@playwright/test";
import { fakeService, login, makeBot, SCREENS } from "./helpers";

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
    const onTop = await page.locator('[data-tip="send"]').evaluate((tip) => {
      const r = tip.getBoundingClientRect();
      const at = document.elementFromPoint(
        r.left + r.width / 2,
        r.top + r.height / 2,
      );
      return tip.contains(at);
    });
    expect(onTop).toBe(false);
  } finally {
    await svc.stop();
    await ctx.close();
  }
});
