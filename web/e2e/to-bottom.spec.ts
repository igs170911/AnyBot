import { expect, test } from "@playwright/test";
import { expand } from "./expandHelpers";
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

test("every new answer is in view, and sending from far up goes back down", async ({
  page,
  context,
}) => {
  const P = "這是一段比較長的回答，用來把畫面撐開。".repeat(12);
  let n = 0;
  const svc = await loopService(() => ({
    say: `${P}\n\n${P}\n\n${P}\n\n結尾 ${++n}`,
  }));
  await login(context);
  const bot = await loopBot(context, "一直跟著", svc);
  try {
    await page.goto(`/#/chat/${bot}`);
    const last = page.locator(".reply .text p").last();
    for (let i = 1; i <= 5; i++) {
      if (i === 5)
        await page.locator(".chat-scroll").evaluate((el) => el.scrollTo(0, 0));
      await page.getByLabel("訊息").fill(`問題 ${i}`);
      await page.getByLabel("訊息").press("Enter");
      await expect(page.locator(".reply .text")).toHaveCount(i);
      await expect(last).toContainText("結尾");
      await expect(last).toBeInViewport();
    }
  } finally {
    await context.request.delete(`/api/bots/${bot}`);
    await svc.stop();
  }
});

for (const [w, h] of [
  [1440, 900],
  [390, 844],
] as const) {
  test(`the question of a long answer is one press away at ${w}px`, async ({
    page,
    context,
  }) => {
    await page.setViewportSize({ width: w, height: h });
    const svc = await loopService(() => ({ say: LONG }));
    await login(context);
    const bot = await loopBot(context, `回到問題${w}`, svc);
    try {
      await page.goto(`/#/chat/${bot}`);
      for (const [n, q] of ["第一個問題", "第二個問題"].entries()) {
        await page.getByLabel("訊息").fill(q);
        await page.getByLabel("訊息").press("Enter");
        await expect(page.locator(".reply .text")).toHaveCount(n + 1);
        await expect(page.locator(".reply .text").last()).toContainText(
          "第 80 行",
        );
      }
      // the phone in the dark, the desktop in the light: both looks are in the screenshots
      if (w < 720) await page.emulateMedia({ colorScheme: "dark" });
      const opener = page.getByRole("button", { name: "這段對話問過的" });
      await opener.click();
      const list = page.getByRole("menu", { name: "這段對話問過的" });
      await expand(page, `questions-${w}`, list, opener);
      await list.getByRole("menuitem", { name: "第一個問題" }).click();
      await expect(
        page.locator(".bubble", { hasText: "第一個問題" }),
      ).toBeInViewport();
      // the question is in view, so nothing repeats it
      await expect(opener).toHaveCount(0);
    } finally {
      await context.request.delete(`/api/bots/${bot}`);
      await svc.stop();
    }
  });
}
