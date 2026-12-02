import { expect, test } from "@playwright/test";
import { fakeService, login, makeBot, SCREENS } from "./helpers";

test("first_use_tips_show_once", async ({ page, context }) => {
  const svc = await fakeService({
    say: "有這三樣就很夠了，做個**番茄炒蛋吐司**。",
  });
  try {
    await login(context);
    const id = await makeBot(context, "提示用", [svc]);
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(`/#/chat/${id}`);
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
    await page.getByLabel("訊息").fill("晚餐怎麼辦？");
    await page.getByLabel("訊息").press("Enter");
    const reply = page.locator(".msg-row:not(.user)").first();
    await expect(reply.locator(".reply .text")).toContainText("番茄炒蛋吐司");

    await reply.hover();
    const tip = page.locator('[data-tip="reply"]');
    await expect(tip).toBeVisible();
    await expect(tip).toContainText("滑過回答就有這些");
    await expect(tip).toContainText("1／2");
    const b = await tip.boundingBox();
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
    await svc.stop();
  }
});
