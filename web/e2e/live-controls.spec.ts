import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import {
  type BrowserContext,
  expect,
  type Locator,
  type Page,
  test,
} from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";

/** The Bot's picture at every width of its drawer, and in the hands of someone with a phone (FR-br-13, FR-br-14). */

const PAGE = `<!doctype html><meta charset="utf-8"><title>店</title>
<body style="margin:0;height:3000px"><input id="who" style="display:block;width:600px;height:200px;font-size:60px"
oninput="document.title='寫了'+this.value"><button style="width:600px;height:200px" onclick="document.title='付了'">付款</button>
<script>addEventListener('scroll',()=>{if(scrollY>100)document.title='捲了'})</script>`;

async function shop() {
  const server = createServer((_req, res) => {
    res.setHeader("Content-Type", "text/html; charset=utf-8");
    res.end(PAGE);
  });
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
  const { port } = server.address() as AddressInfo;
  return {
    url: `http://127.0.0.1:${port}/`,
    stop: () => {
      server.closeAllConnections();
      return new Promise<void>((r) => server.close(() => r()));
    },
  };
}

/** A Bot that opened the page and waits, so its tab stays; the drawer is open on it. */
async function open(context: BrowserContext, page: Page, name: string) {
  const site = await shop();
  const svc = await loopService(
    (_s, n): Move =>
      n === 0
        ? {
            call: [
              { name: "browser", args: { action: "open", url: site.url } },
            ],
          }
        : n === 1
          ? { call: [{ name: "wait", args: { seconds: 80 } }] }
          : { say: "好了。" },
  );
  await login(context);
  const bot = await loopBot(context, name, svc, {
    "bot.max_steps": 100,
    "bot.permission_mode": "allow_all",
  });
  await page.goto(`/#/chat/${bot}`);
  await page.getByLabel("訊息").fill("打開商店");
  await page.getByRole("button", { name: "送出", exact: true }).click();
  await expect
    .poll(() => svc.seen.length, { timeout: 60_000 })
    .toBeGreaterThanOrEqual(2);
  await page
    .locator(".top")
    .getByRole("button", { name: "Bot 的畫面" })
    .click();
  const drawer = page.locator(".ui-drawer");
  await expect(
    drawer.getByRole("img", { name: /瀏覽器現在的畫面/ }),
  ).toBeVisible({ timeout: 15_000 });
  return {
    drawer,
    done: async () => {
      await context.request.delete(`/api/bots/${bot}`);
      await svc.stop();
      await site.stop();
    },
  };
}

/** Every button of `bar` is wholly inside it and inside the window. */
async function allInSight(bar: Locator, at: string) {
  const out = await bar.evaluate((el) => {
    const r = el.getBoundingClientRect();
    const right = Math.min(r.right, window.innerWidth);
    const drawer = el.closest(".ui-drawer");
    return (
      [...el.querySelectorAll("button")]
        // the drawer is drawn inside the chat's bar, and stands beside it
        .filter((b) => b.closest(".ui-drawer") === drawer)
        .map((b) => ({ b, at: b.getBoundingClientRect() }))
        .filter((x) => x.at.width > 0)
        .filter((x) => x.at.left < r.left - 1 || x.at.right > right + 1)
        .map((x) => x.b.getAttribute("aria-label") ?? x.b.textContent)
    );
  });
  expect(out, at).toEqual([]);
}

test("no_button_leaves_the_bar_however_narrow_the_drawer_or_the_window_is", async ({
  page,
  context,
}) => {
  test.setTimeout(150_000);
  await page.setViewportSize({ width: 1440, height: 900 });
  const { drawer, done } = await open(context, page, "寬窄畫面");
  const head = drawer.locator(".ui-drawer-head");
  const bar = drawer.locator(".live-bar");
  const chat = page.locator(".main .top");
  for (const [w, h] of [
    [1440, 900],
    [1280, 640],
    [1101, 700],
    [1000, 700],
    [721, 600],
    [390, 844],
  ] as const) {
    await page.setViewportSize({ width: w, height: h });
    const at = `${w}x${h}`;
    await expect(drawer.getByRole("button", { name: "關閉" })).toBeVisible();
    await allInSight(head, at);
    await allInSight(bar, at);
    if (w > 1100) {
      await allInSight(chat, at);
      // the chat's bar ends where the drawer starts
      const [c, d] = [await chat.boundingBox(), await drawer.boundingBox()];
      expect((c?.x ?? 0) + (c?.width ?? 0), at).toBeLessThanOrEqual(
        (d?.x ?? 0) + 1,
      );
      // the whole page is seen, not cut at the foot
      const shot = await drawer.locator(".live-shot").boundingBox();
      const foot = await drawer.locator(".ui-drawer-foot").boundingBox();
      expect((shot?.y ?? 0) + (shot?.height ?? 0), at).toBeLessThanOrEqual(
        (foot?.y ?? 0) + 1,
      );
    }
  }
  // dragged to its narrowest
  await page.setViewportSize({ width: 1440, height: 900 });
  await drawer.locator(".ui-splitter").focus();
  await page.keyboard.press("Home");
  await expect.poll(async () => (await drawer.boundingBox())?.width).toBe(320);
  await allInSight(head, "320");
  await allInSight(bar, "320");
  await page.screenshot({ path: `${SCREENS}/live-narrow-1440.png` });
  await done();
});

test.describe("on a phone", () => {
  test.use({
    viewport: { width: 390, height: 844 },
    hasTouch: true,
    isMobile: true,
  });
  // Chromium here has no on-screen keyboard: what an iPhone reports when it opens is played
  test.beforeEach(({ context }) =>
    context.addInitScript(() => {
      const seen = Object.assign(new EventTarget(), {
        height: innerHeight,
        scale: 1,
        offsetTop: 0,
      });
      Object.defineProperty(window, "visualViewport", { value: seen });
    }),
  );
  const phoneKeys = (page: Page, px: number) =>
    page.evaluate((k) => {
      const seen = window.visualViewport as unknown as { height: number };
      seen.height = document.documentElement.clientHeight - k;
      window.visualViewport?.dispatchEvent(new Event("resize"));
    }, px);

  test("fingers_and_the_buttons_under_the_picture_drive_the_page", async ({
    page,
    context,
  }) => {
    test.setTimeout(150_000);
    const { drawer, done } = await open(context, page, "手機操作");
    const title = (words: string) =>
      expect(
        drawer.getByRole("textbox", { name: "網址", includeHidden: true }),
      ).toHaveAttribute("title", words, { timeout: 10_000 });
    const shot = drawer.getByRole("img", { name: /瀏覽器現在的畫面/ });
    /** Touch the picture at a place of the page. */
    const tap = async (x: number, y: number) => {
      const w = Number(await shot.getAttribute("width"));
      const box = await shot.boundingBox();
      if (!box || !w) throw new Error("no picture");
      const by = box.width / w;
      await page.touchscreen.tap(box.x + x * by, box.y + y * by);
    };
    await page.screenshot({ path: `${SCREENS}/live-pad-390.png` });
    await tap(300, 300);
    await title("付了");
    await expect(drawer).toContainText("你在操作");
    // the words go where the finger was
    await tap(300, 100);
    await drawer.getByRole("button", { name: "鍵盤", exact: true }).tap();
    await phoneKeys(page, 336);
    const cdp = await context.newCDPSession(page);
    const word = (text: string) =>
      cdp.send("Input.imeSetComposition", {
        text,
        selectionStart: text.length,
        selectionEnd: text.length,
      });
    await word("王小明");
    await page.screenshot({ path: `${SCREENS}/live-keys-390.png` });
    await cdp.send("Input.insertText", { text: "王小明" });
    await title("寫了王小明");
    // Ctrl waits for the next key, also where the keyboard begins a word with it
    await drawer.getByRole("button", { name: "Ctrl" }).tap();
    await word("a");
    await expect(drawer.getByRole("button", { name: "Ctrl" })).toHaveAttribute(
      "aria-pressed",
      "false",
    );
    await page.keyboard.insertText("王小芳");
    await title("寫了王小芳");
    // the picture and every key are above the keyboard, a finger wide
    const end = await drawer.locator(".live-board").boundingBox();
    expect((end?.y ?? 0) + (end?.height ?? 0)).toBeLessThanOrEqual(844 - 336);
    const pic = await shot.boundingBox();
    expect(pic?.y ?? 0).toBeGreaterThan(0);
    expect((pic?.y ?? 0) + (pic?.height ?? 0)).toBeLessThanOrEqual(
      (end?.y ?? 0) + 1,
    );
    for (const key of await drawer.locator(".live-board button").all())
      expect((await key.boundingBox())?.width).toBeGreaterThanOrEqual(44);
    await drawer.getByRole("button", { name: "收起" }).tap();
    await phoneKeys(page, 0);
    await drawer.getByRole("button", { name: "刪除" }).tap();
    await title("寫了王小");
    await drawer.getByRole("button", { name: "放大" }).tap();
    await expect
      .poll(async () => (await shot.boundingBox())?.width ?? 0)
      .toBeGreaterThan(800);
    await page.screenshot({ path: `${SCREENS}/live-pad-near-390.png` });
    await drawer.getByRole("button", { name: "縮小" }).tap();
    await drawer.getByRole("button", { name: "往下捲" }).tap();
    await title("捲了");
    await drawer.getByRole("button", { name: "交還給 Bot" }).tap();
    await expect(drawer.getByText("你在操作")).toHaveCount(0);
    await done();
  });
});
