import { expect, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService } from "./loopHelpers";

/** Scrolled a while up in a chat, 「到最新」 shows up and takes you back to the bottom. */

const LONG = Array.from({ length: 80 }, (_, n) => `第 ${n + 1} 行`).join(
  "\n\n",
);

test.beforeEach(async ({ context }) => {
  await context.addInitScript(() =>
    localStorage.setItem("anybot.tips.seen", JSON.stringify(["reply", "send"])),
  );
});

for (const [w, h] of [
  [1440, 900],
  [390, 844],
] as const) {
  test(`到最新 appears after scrolling up and goes back down at ${w}px`, async ({
    page,
    context,
  }) => {
    await page.setViewportSize({ width: w, height: h });
    const svc = await loopService(() => ({ say: LONG }));
    await login(context);
    const bot = await loopBot(context, `捲動${w}`, svc);
    try {
      await page.goto(`/#/chat/${bot}`);
      await page.getByLabel("訊息").fill("說長一點");
      await page.getByLabel("訊息").press("Enter");
      await expect(page.locator(".reply .text").last()).toContainText(
        "第 80 行",
      );
      const jump = page.getByRole("button", { name: "到最新" });
      // at the bottom there is nothing to jump to
      await expect(jump).toHaveCount(0);
      const box = page.locator(".chat-scroll");
      await box.evaluate((el) => el.scrollTo({ top: 0 }));
      await expect(jump).toBeVisible();
      await page.screenshot({ path: `${SCREENS}/to-bottom-${w}.png` });
      await jump.click();
      await expect
        .poll(() =>
          box.evaluate(
            (el) => el.scrollHeight - el.scrollTop - el.clientHeight,
          ),
        )
        .toBeLessThan(4);
      await expect(jump).toHaveCount(0);
      await expect(page.getByText("第 80 行")).toBeInViewport();
    } finally {
      await context.request.delete(`/api/bots/${bot}`);
      await svc.stop();
    }
  });
}
