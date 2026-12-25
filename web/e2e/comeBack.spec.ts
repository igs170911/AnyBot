import { expect, test } from "@playwright/test";
import { fakeService, login, makeBot, SCREENS } from "./helpers";

// INV-follow-2, on the running server: the service is away, nobody presses anything, and the answer still comes.
test("模型服務斷線後，Bot 自己再試並做完", async ({ page, context }) => {
  // the first try by itself comes after one real minute
  test.setTimeout(150_000);
  await login(context);
  const svc = await fakeService({
    failAnswers: 4,
    failWith: { status: 429, code: "rate_limit_exceeded" },
    say: "週報整理好了。",
  });
  const bot = await makeBot(context, "自己回來", [svc]);
  try {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(`/#/chat/${bot}`);
    const box = page.getByRole("textbox", { name: "訊息" });
    await box.fill("幫我整理週報");
    await box.press("Enter");
    const says = page.getByText("1 分鐘後會自動再試（第 1 次）");
    await expect(says).toBeVisible({ timeout: 30_000 });
    await page.screenshot({ path: `${SCREENS}/comeback-away-1440.png` });
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(says).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/comeback-away-390.png` });
    await page.setViewportSize({ width: 1440, height: 900 });
    await expect(page.getByText("週報整理好了。").first()).toBeVisible({
      timeout: 90_000,
    });
    expect(svc.asked).toHaveLength(1);
    // what is over is not said any more
    await expect(says).toBeHidden();
    await page.screenshot({ path: `${SCREENS}/comeback-done-1440.png` });
  } finally {
    await context.request.delete(`/api/bots/${bot}`);
    await svc.stop();
  }
});
