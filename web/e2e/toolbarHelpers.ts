import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { expect, type Page, type test as Test } from "@playwright/test";
import { expand } from "./expandHelpers";
import { login } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";

/** The Bot's browser toolbar: a shop whose button opens a sign-in popup, and the drawer on it. */

const PAGES: Record<string, string> = {
  "/": `<!doctype html><meta charset="utf-8"><title>店</title>
<h1>結帳</h1><button id="pop" style="display:block;width:300px;height:200px" onclick="window.open('/login','sign','width=480,height=600')">用 Google 登入</button>
<a href="/second">第二頁</a>`,
  "/login": `<!doctype html><meta charset="utf-8"><title>登入</title><h1>選一個帳號</h1>`,
  "/second": `<!doctype html><meta charset="utf-8"><title>第二頁</title><h1>第二頁</h1>`,
};

export async function toolbarSite() {
  const server = createServer((req, res) => {
    res.setHeader("Content-Type", "text/html; charset=utf-8");
    res.end(PAGES[req.url ?? "/"] ?? PAGES["/"]);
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

export const card = (page: Page) =>
  page.getByRole("region", { name: "權限核准" });

/** Allow what the Bot asks for, until `done` is true or `tries` seconds pass. */
export async function allowAsked(page: Page, tries = 6) {
  for (let i = 0; i < tries; i++) {
    const ask = card(page);
    if (await ask.isVisible().catch(() => false))
      await ask.getByRole("button", { name: "這次允許" }).click();
    await page.waitForTimeout(1000);
  }
}

/** A Bot that opens the shop and waits, and its browser drawer open on the shop. */
export async function openShopDrawer(
  page: Page,
  context: Parameters<typeof login>[0],
  name: string,
) {
  const site = await toolbarSite();
  const svc = await loopService(
    (_s, n): Move =>
      n === 0
        ? {
            call: [
              { name: "browser", args: { action: "open", url: site.url } },
            ],
          }
        : n === 1
          ? { call: [{ name: "wait", args: { seconds: 110 } }] }
          : { say: "開好了。" },
  );
  await login(context);
  const bot = await loopBot(context, name, svc, { "bot.max_steps": 100 });
  await page.goto(`/#/chat/${bot}`);
  await page.getByLabel("訊息").fill("打開商店");
  await page.getByLabel("訊息").press("Enter");
  await allowAsked(page);
  const head = page.locator(".top").getByRole("button", { name: "對話選項" });
  await head.click();
  await page.getByRole("menuitem", { name: "Bot 的畫面" }).click();
  const drawer = page.locator(".ui-drawer");
  await expect(
    drawer.getByRole("img", { name: /瀏覽器現在的畫面/ }),
  ).toBeVisible({ timeout: 15_000 });
  return {
    site,
    drawer,
    stop: async () => {
      await context.request.delete(`/api/bots/${bot}`);
      await page
        .getByRole("button", { name: "停止", exact: true })
        .click({ timeout: 2000 })
        .catch(() => {});
      await site.stop();
      await svc.stop();
    },
  };
}

/** Press the shop's button in the picture (it opens the sign-in popup). */
export async function pressSignIn(page: Page) {
  const shot = page
    .locator(".ui-drawer")
    .getByRole("img", { name: /瀏覽器現在的畫面/ });
  const w = Number(await shot.getAttribute("width"));
  const h = Number(await shot.getAttribute("height"));
  const box = await shot.boundingBox();
  if (!box || !w || !h) throw new Error("no picture to click");
  await page.mouse.click(
    box.x + (box.width * 150) / w,
    box.y + (box.height * 170) / h,
  );
}

/** The tab list with a popup open, in a window of `size`: inside it and off its button. */
export async function tabListCases(
  page: Page,
  context: Parameters<typeof login>[0],
  tag: string,
  size: { width: number; height: number },
) {
  await page.setViewportSize(size);
  const shop = await openShopDrawer(page, context, `Tabs${tag}`);
  try {
    await pressSignIn(page);
    const opener = shop.drawer.getByRole("button", { name: "分頁（2）" });
    await expect(opener).toBeVisible({ timeout: 15_000 });
    await opener.click();
    await expand(
      page,
      `${tag}-live-tabs`,
      page.getByRole("menu", { name: "這段對話的分頁" }),
      opener,
    );
  } finally {
    await shop.stop();
  }
}

/** The two `expand_browser_tabs_*` tests of 全部展開 (kept here so expand.spec.ts stays short). */
export function registerTabListCases(test: typeof Test) {
  for (const [tag, size] of [
    ["desktop", { width: 1440, height: 900 }],
    ["phone", { width: 390, height: 844 }],
  ] as const) {
    test(`expand_browser_tabs_${tag}`, async ({ page, context }) => {
      test.setTimeout(120_000);
      await tabListCases(page, context, tag, size);
    });
  }
}
