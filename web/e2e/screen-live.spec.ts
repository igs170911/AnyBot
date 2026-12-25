import { writeFileSync } from "node:fs";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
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
    const img = drawer.getByLabel(/的螢幕現在的畫面/);
    await expect(img).toBeVisible();
    await shot(page, "screen-live-drawer");
    await drawer.getByRole("button", { name: "關閉" }).click();
    await expect(drawer).toHaveCount(0);
    await shot(page, "screen-live-card");
    await card.getByRole("button", { name: "Bot 的畫面" }).click();
    await expect(drawer).toBeVisible();

    // a pointer passing over the picture takes nothing (the video starts again in the reopened drawer)
    await expect(img).toBeVisible({ timeout: 20_000 });
    const box = await img.boundingBox();
    expect(box).not.toBeNull();
    if (!box) return;
    await page.mouse.move(box.x + 30, box.y + 30);
    await expect(drawer.getByText("你在操作")).toHaveCount(0);
    // the first press takes it over (no button to press first): the Bot is paused and the click lands
    // the fake screen is 1280×720: its 「Calculator」 button is at (80, 220)
    await page.mouse.click(
      box.x + (80 / 1280) * box.width,
      box.y + (220 / 720) * box.height,
    );
    await expect(drawer.getByText("你在操作")).toBeVisible();
    await expect(page.locator(".mood")).toContainText("Bot 已暫停");
    await shot(page, "screen-live-taken");
    // Esc is the screen's now, not the drawer's
    await page.keyboard.press("Escape");
    await expect(drawer).toBeVisible();
    // in full screen the whole picture is seen, as large as it goes, with the way back at the top
    await drawer.getByRole("button", { name: "全螢幕", exact: true }).click();
    const stage = page.locator(".live-stage:fullscreen");
    await expect(
      stage.getByRole("button", { name: "交還給 Bot" }),
    ).toBeVisible();
    await expect
      .poll(async () => (await img.boundingBox())?.width)
      .toBeGreaterThan(1430);
    await shot(page, "screen-live-full");
    await page.mouse.move(720, 4);
    await stage.getByRole("button", { name: "離開全螢幕" }).click();
    await expect(stage).toHaveCount(0);
    // it is video that plays (WebRTC, H.264), not a picture swapped in
    await expect
      .poll(
        () =>
          img.evaluate(
            (v: HTMLVideoElement) =>
              v.videoWidth > 0 && !v.paused && v.readyState >= 2,
          ),
        { timeout: 15_000 },
      )
      .toBe(true);

    // the Bot goes on while the person drives: its click waits and is not sent
    // (the drawer sits beside the chat: the card can be clicked with it open)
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

// FR-scr-16, FR-br-13, FR-br-14: the Bot used the screen, then a page, then asks: the drawer opens on the
// page; the title bar switches to the screen; taking over says the same thing on either
test("a_question_after_a_page_opens_the_page_and_the_title_bar_switches_to_the_screen", async ({
  browser,
}) => {
  test.setTimeout(180_000);
  const dir = freshDir("e2e-live-both");
  writeFileSync(`${dir}/fake-screen`, "");
  const server = await startServer(dir);
  const web = createServer((_q, res) => {
    res.setHeader("Content-Type", "text/html; charset=utf-8");
    res.end("<!doctype html><title>小店</title><h1>小店</h1>");
  });
  await new Promise<void>((r) => web.listen(0, "127.0.0.1", r));
  const url = `http://127.0.0.1:${(web.address() as AddressInfo).port}/`;
  const svc = await loopService((s): Move => {
    switch (s.results) {
      case 0:
        return {
          call: [
            { name: "computer", args: { action: "click", name: "Open files" } },
          ],
        };
      case 1:
        return { call: [{ name: "browser", args: { action: "open", url } }] };
      case 2:
        return {
          call: [
            {
              name: "ask_user",
              args: { question: "請看一下網頁", choices: ["好了"] },
            },
          ],
        };
      default:
        return { say: "好。" };
    }
  });
  const ctx = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  try {
    await login(ctx);
    const bot = await loopBot(ctx, "兩種畫面", svc, {
      "bot.tools.screen": true,
      "bot.tools.browser": true,
      "bot.permission_mode": "allow_all",
    });
    const page = await ctx.newPage();
    await page.goto(`/#/chat/${bot}`);
    await page.getByLabel("訊息").fill("看螢幕再開網頁");
    await page.getByLabel("訊息").press("Enter");
    const card = page.getByRole("region", { name: "兩種畫面 問你" });
    await expect(card).toBeVisible({ timeout: 90_000 });
    // it opens on the page the question is about, wide
    const drawer = page.locator(".ui-drawer");
    await expect(drawer).toContainText("Bot 的瀏覽器");
    await expect(drawer.getByRole("img", { name: /瀏覽器/ })).toBeVisible({
      timeout: 20_000,
    });
    const wide = await drawer.boundingBox();
    expect(wide?.width ?? 0).toBeGreaterThan(700);
    await shot(page, "live-both-browser");
    // the question card is beside the drawer, not under it: it can be clicked
    const choice = card.getByRole("button", { name: "好了" });
    const at = await choice.boundingBox();
    expect(
      (at?.x ?? 0) + (at?.width ?? 0),
      "card left of drawer",
    ).toBeLessThanOrEqual(wide?.x ?? 0);
    // the title bar switches to the screen; taking over works the same
    const pick = async (name: RegExp) => {
      await drawer.getByRole("button", { name: "要看哪一個" }).click();
      await page.getByRole("option", { name }).click();
    };
    await pick(/的螢幕/);
    await expect(drawer.getByLabel(/的螢幕現在的畫面/)).toBeVisible();
    await shot(page, "live-both-screen");
    await drawer
      .getByLabel(/的螢幕現在的畫面/)
      .click({ position: { x: 5, y: 5 } });
    await expect(page.locator(".mood")).toContainText("Bot 已暫停");
    await drawer.getByRole("button", { name: "放大" }).click();
    await shot(page, "live-both-full");
    await drawer.getByRole("button", { name: "縮小" }).click();
    await pick(/Bot 的瀏覽器/);
    // the screen is the one taken: give it back there (the wide drawer covers the status line)
    await pick(/的螢幕/);
    await drawer.getByRole("button", { name: "交還給 Bot" }).click();
    await expect(page.locator(".mood")).not.toContainText("Bot 已暫停");
    await page.setViewportSize({ width: 390, height: 844 });
    await page.waitForTimeout(300);
    await shot(page, "live-both-390");
    const phone = await drawer.boundingBox();
    expect(phone?.width ?? 0, "full width on a phone").toBeGreaterThanOrEqual(
      389,
    );
  } finally {
    await ctx.close();
    await svc.stop();
    await server.stop();
    web.closeAllConnections();
    web.close();
  }
});

// FR-scr-14, FR-scr-15: pin the picture (it is still there after a reload and says which conversation it is),
// open it in a window of its own, and drag in it
test("a_pinned_screen_stays_opens_in_its_own_window_and_takes_a_drag", async ({
  browser,
}) => {
  test.setTimeout(180_000);
  const dir = freshDir("e2e-live-pin");
  writeFileSync(`${dir}/fake-screen`, "");
  const server = await startServer(dir);
  const svc = await loopService((s): Move => {
    switch (s.results) {
      case 0:
        return { call: [{ name: "computer", args: { action: "screenshot" } }] };
      case 1:
        return {
          call: [
            {
              name: "ask_user",
              args: { question: "請看一下螢幕", choices: ["好了"] },
            },
          ],
        };
      default:
        return { say: "好。" };
    }
  });
  const ctx = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  try {
    await login(ctx);
    const bot = await loopBot(ctx, "釘住手", svc, {
      "bot.tools.screen": true,
      "bot.permission_mode": "allow_all",
    });
    const page = await ctx.newPage();
    await page.goto(`/#/chat/${bot}`);
    await page.getByLabel("訊息").fill("看螢幕");
    await page.getByLabel("訊息").press("Enter");
    const card = page.getByRole("region", { name: "釘住手 問你" });
    await expect(card).toBeVisible({ timeout: 60_000 });
    const drawer = page.locator(".ui-drawer");
    const img = drawer.getByLabel(/的螢幕現在的畫面/);
    await expect(img).toBeVisible();
    // pin: the title says which machine and which conversation
    await drawer.getByRole("button", { name: "釘住", exact: true }).click();
    await expect(
      drawer.getByRole("button", { name: "取消釘住" }),
    ).toBeVisible();
    await expect(drawer.locator(".ui-drawer-lead")).toContainText("的螢幕（");
    await shot(page, "live-pinned-1440");
    // drag in the picture: the press takes it over, and the pointer goes on outside the picture
    const box = await img.boundingBox();
    expect(box).not.toBeNull();
    if (!box) return;
    await page.mouse.move(box.x + 40, box.y + 40);
    await page.mouse.down();
    await page.mouse.move(box.x + 200, box.y + 120, { steps: 6 });
    await expect(drawer.getByText("你在操作")).toBeVisible();
    await shot(page, "live-dragging-1440");
    await page.mouse.up();
    await drawer.getByRole("button", { name: "交還給 Bot" }).click();
    // a reload: the pinned picture is still open
    await page.reload();
    await expect(page.locator(".ui-drawer")).toContainText("的螢幕（");
    // the same picture in a window of its own
    const opened = ctx.waitForEvent("page");
    await page
      .locator(".ui-drawer")
      .getByRole("button", { name: "在新視窗開" })
      .click();
    const win = await opened;
    await win.setViewportSize({ width: 1440, height: 900 });
    await expect(win.getByLabel(/的螢幕現在的畫面/)).toBeVisible({
      timeout: 20_000,
    });
    await expect(win.locator(".ui-drawer")).toHaveCount(0);
    await win.screenshot({ path: `${SCREENS}/live-window-1440.png` });
    // malformed or bare #/live shows an empty state instead of a blank page
    await win.goto("/#/live");
    await expect(win.getByText("這個畫面現在看不到")).toBeVisible();
    await win.close();
    await page
      .locator(".ui-drawer")
      .getByRole("button", { name: "關閉" })
      .click();
  } finally {
    await ctx.close();
    await svc.stop();
    await server.stop();
  }
});

// INV-live-5: only the page's own port gets through (a reverse proxy, an SSH tunnel, a firewall): the picture
// comes anyway, by the page's own connection, and can be driven
test("the_screen_shows_when_only_the_page_itself_can_be_reached", async ({
  browser,
}) => {
  test.setTimeout(120_000);
  const dir = freshDir("e2e-live-one-port");
  writeFileSync(`${dir}/fake-screen`, "");
  const server = await startServer(dir);
  const ctx = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  try {
    await login(ctx);
    // the browser is never told an address it could send UDP to
    await ctx.addInitScript({
      content: `{
        const real = RTCPeerConnection.prototype.setRemoteDescription;
        RTCPeerConnection.prototype.setRemoteDescription = function (d) {
          return real.call(this, { type: d.type, sdp: d.sdp.replace(/^a=candidate:.*\\r?\\n/gm, "") });
        };
      }`,
    });
    const page = await ctx.newPage();
    const lines: string[] = [];
    page.on("websocket", (w) => lines.push(new URL(w.url()).pathname));
    await page.goto("/#/live/1/screen:1");
    const video = page.getByLabel(/的螢幕現在的畫面/);
    await expect(video).toBeVisible({ timeout: 10_000 });
    expect(lines).toContain("/api/machines/1/screen/video");
    // the encoder of the test build plays one recorded 320×180 picture
    expect(
      await video.evaluate((v: HTMLVideoElement) => [
        v.videoWidth,
        v.videoHeight,
      ]),
    ).toEqual([320, 180]);
    await video.click({ position: { x: 5, y: 5 } });
    await expect(page.getByText("你在操作")).toBeVisible();
    // it is still today's picture after longer than a dead line is waited for
    await page.waitForTimeout(6000);
    await expect(page.getByText("重新連線中")).toHaveCount(0);
    await shot(page, "live-one-port-1440");
  } finally {
    await ctx.close();
    await server.stop();
  }
});
