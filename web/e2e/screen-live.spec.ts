import { writeFileSync } from "node:fs";
import { expect, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";
import { freshDir, startServer } from "./machineHelpers";

/**
 * The live view of a screen (#127): the Bot works on a fake screen (a server whose data folder has a
 * `fake-screen` file), the person opens 「○○ 的螢幕」 from the question card, takes over, clicks in the
 * picture, and gives the screen back; the Bot's waiting step is not done and it looks again first.
 */
test.describe.configure({ mode: "serial" });

const shot = (page: import("@playwright/test").Page, name: string) =>
  page.screenshot({ path: `${SCREENS}/${name}.png` });

// FR-scr-13, FR-scr-14, FR-scr-15, FR-scr-16
test("the_person_opens_the_screen_takes_over_clicks_and_gives_it_back", async ({
  browser,
}) => {
  test.setTimeout(180_000);
  const dir = freshDir("e2e-screen-live");
  writeFileSync(`${dir}/fake-screen`, "");
  const server = await startServer(dir);
  const svc = await loopService((s): Move => {
    switch (s.results) {
      case 0:
        return { call: [{ name: "computer", args: { action: "screenshot" } }] };
      case 1:
        return {
          call: [
            { name: "computer", args: { action: "click", name: "Open files" } },
          ],
        };
      case 2:
        return {
          call: [
            {
              name: "ask_user",
              args: {
                question: "請你看一下螢幕",
                choices: ["我完成了", "跳過"],
              },
            },
          ],
        };
      case 3:
        return {
          call: [
            { name: "computer", args: { action: "click", name: "Calculator" } },
          ],
        };
      case 4:
        return { call: [{ name: "computer", args: { action: "screenshot" } }] };
      default:
        return { say: "已經重新看過畫面，繼續。" };
    }
  });
  const ctx = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  try {
    await login(ctx);
    const bot = await loopBot(ctx, "螢幕手", svc, {
      "bot.tools.screen": true,
      "bot.permission_mode": "allow_all",
    });
    const page = await ctx.newPage();
    await page.goto(`/#/chat/${bot}`);
    await page.getByLabel("訊息").fill("操作一下螢幕");
    await page.getByLabel("訊息").press("Enter");

    // the Bot has the screen and asks: the drawer opens by itself, once
    const card = page.getByRole("region", { name: "螢幕手 問你" });
    await expect(card).toBeVisible({ timeout: 60_000 });
    const drawer = page.locator(".ui-drawer");
    await expect(drawer).toContainText("的螢幕");
    const img = drawer.getByAltText(/的螢幕現在的畫面/);
    await expect(img).toBeVisible();
    await shot(page, "screen-live-drawer");
    await drawer.getByRole("button", { name: "關閉" }).click();
    await expect(drawer).toHaveCount(0);
    await shot(page, "screen-live-card");
    await card.getByRole("button", { name: "打開即時畫面" }).click();
    await expect(drawer).toBeVisible();

    // take over: the status line says the Bot is paused, the picture takes clicks
    await drawer.getByRole("button", { name: "我來操作" }).click();
    await expect(drawer.getByText("你在操作")).toBeVisible();
    await expect(page.locator(".mood")).toContainText("Bot 已暫停");
    await shot(page, "screen-live-taken");
    const before = await img.getAttribute("src");
    const box = await img.boundingBox();
    expect(box).not.toBeNull();
    if (!box) return;
    // the fake screen is 1280×720: its 「Calculator」 button is at (80, 220)
    await page.mouse.click(
      box.x + (80 / 1280) * box.width,
      box.y + (220 / 720) * box.height,
    );
    await expect
      .poll(async () => await img.getAttribute("src"), { timeout: 15_000 })
      .not.toBe(before);

    // the Bot goes on while the person drives: its click waits and is not sent
    await card.getByRole("button", { name: "我完成了" }).click();
    await page.waitForTimeout(1500);
    expect(svc.seen.length).toBe(4);
    await drawer.getByRole("button", { name: "交還給 Bot" }).click();
    await expect(page.locator(".reply .text").last()).toContainText(
      "已經重新看過畫面",
      { timeout: 60_000 },
    );
    // the step that waited was not done: the Bot was told so and looked again
    expect(svc.seen.at(-2)?.toolOut).toContain("使用者剛剛自己操作過螢幕");
    expect(svc.seen).toHaveLength(6);
    await shot(page, "screen-live-after");

    // a phone: the same drawer, full width
    await page.setViewportSize({ width: 390, height: 844 });
    await page.waitForTimeout(300);
    await shot(page, "screen-live-390");
  } finally {
    await ctx.close();
    await svc.stop();
    await server.stop();
  }
});
