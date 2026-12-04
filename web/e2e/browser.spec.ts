import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { expect, type Page, test } from "@playwright/test";
import { login, SCREENS } from "./helpers";
import { loopBot, loopService, type Move } from "./loopHelpers";

/** The browser: its card on 管理 › 安全, the Bot's switch, and the gate in front of a click. */

const PAGE = `<!doctype html><meta charset="utf-8"><title>店</title>
<h1>結帳</h1><button id="pay" style="display:block;width:300px;height:200px" onclick="document.title='paid'">付款</button>`;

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

const say = async (page: Page, text: string) => {
  await page.getByLabel("訊息").fill(text);
  await page.getByLabel("訊息").press("Enter");
};
const card = (page: Page) => page.getByRole("region", { name: "權限核准" });

// FR-br-2, FR-br-24
test("the browser card adds a profile, gives it to a Bot, and keeps its settings", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);
  const bot = await context.request.post("/api/bots", {
    data: { name: "BrowserA" },
  });
  expect(bot.ok()).toBeTruthy();
  await page.goto("/#/manage/security");
  await expect(page.getByRole("heading", { name: "瀏覽器" })).toBeVisible();
  await page.getByRole("button", { name: "新增設定檔" }).click();
  await page.getByLabel("設定檔名稱").fill("Work profile");
  await page
    .getByRole("dialog", { name: "新增設定檔" })
    .getByRole("button", { name: "新增", exact: true })
    .click();
  await expect(page.getByText("Work profile")).toBeVisible();
  await expect(page.getByText("沒有 Bot 在用")).toBeVisible();
  await page.getByRole("button", { name: "指定給 Bot" }).click();
  await page
    .getByRole("dialog", { name: /給哪些 Bot 用/ })
    .getByRole("switch", { name: "BrowserA" })
    .click();
  await page.getByRole("button", { name: "存好" }).click();
  await expect(page.getByText("Bot：BrowserA")).toBeVisible();
  await page.getByRole("button", { name: "進階" }).click();
  const wait = page.getByLabel("開網頁最多等幾秒");
  await expect(wait).toHaveValue("12");
  await wait.fill("20");
  await wait.blur();
  await expect(page.getByText("已儲存")).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/browser-card-1440.png` });
  // another open tab hears about it
  await page.reload();
  await page.getByRole("button", { name: "進階" }).click();
  await expect(page.getByLabel("開網頁最多等幾秒")).toHaveValue("20");
  await page.setViewportSize({ width: 390, height: 844 });
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${SCREENS}/browser-card-390.png` });
  await context.request.put("/api/settings/browser.open_wait_s", {
    data: { value: 12 },
  });
});

// FR-bot-16, FR-br-19
test("a Bot's page has the browser switch and, under 進階, the check before posting", async ({
  page,
  context,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await login(context);
  const r = await context.request.post("/api/bots", {
    data: { name: "BrowserB" },
  });
  const { id } = (await r.json()) as { id: number };
  await page.goto(`/#/manage/bot/${id}`);
  const sw = page.getByRole("switch", { name: "瀏覽器", exact: true });
  await expect(sw).toHaveAttribute("aria-checked", "true");
  await sw.click();
  await expect(sw).toHaveAttribute("aria-checked", "false");
  const got = await context.request.get(
    `/api/settings/bot.tools.browser?bot=${id}`,
  );
  expect(((await got.json()) as { value: boolean }).value).toBe(false);
  await page.getByRole("button", { name: /進階/ }).click();
  await expect(
    page.getByRole("switch", { name: "發布前檢查" }),
  ).toHaveAttribute("aria-checked", "false");
  await page.getByLabel("檢查規則").fill("不要提到價格");
  await page.getByLabel("檢查規則").blur();
  await expect(page.getByText("已儲存")).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/browser-bot-switch-1440.png` });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${SCREENS}/browser-bot-switch-390.png` });
});

// FR-br-12
test("clicking a button called 付款 asks first", async ({ page, context }) => {
  test.setTimeout(90_000);
  await page.setViewportSize({ width: 1440, height: 900 });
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
          ? {
              call: [
                { name: "browser", args: { action: "click", text: "付款" } },
              ],
            }
          : { say: "處理好了。" },
  );
  await login(context);
  const bot = await loopBot(context, "BrowserC", svc, {
    // other specs may leave a small step limit on the shared defaults
    "bot.max_steps": 100,
  });
  await page.goto(`/#/chat/${bot}`);
  await say(page, "幫我結帳");
  // opening the local page may ask too; the payment button always does
  for (let i = 0; i < 4; i++) {
    await expect(card(page)).toBeVisible({ timeout: 30_000 });
    if (((await card(page).textContent()) ?? "").includes("付款")) break;
    await card(page).getByRole("button", { name: "這次允許" }).click();
    await expect(card(page)).toHaveCount(0);
  }
  await expect(card(page)).toContainText("付款");
  await page.screenshot({ path: `${SCREENS}/browser-pay-card-1440.png` });
  await card(page).getByRole("button", { name: "這次拒絕" }).click();
  await expect(page.locator(".reply .text").last()).toContainText("處理好了", {
    timeout: 30_000,
  });
  await site.stop();
  await svc.stop();
});

// FR-br-13, NFR-br-2
test("the drawer opened from the status line shows the tab's picture and stops with it", async ({
  page,
  context,
}) => {
  test.setTimeout(90_000);
  await page.setViewportSize({ width: 1440, height: 900 });
  const site = await shop();
  // the tab lives as long as the turn: the Bot opens the page, then waits
  const svc = await loopService(
    (_s, n): Move =>
      n === 0
        ? {
            call: [
              { name: "browser", args: { action: "open", url: site.url } },
            ],
          }
        : n === 1
          ? { call: [{ name: "wait", args: { seconds: 25 } }] }
          : { say: "開好了。" },
  );
  await login(context);
  const bot = await loopBot(context, "BrowserD", svc, {
    // other specs may leave a small step limit on the shared defaults
    "bot.max_steps": 100,
  });
  await page.goto(`/#/chat/${bot}`);
  await say(page, "打開商店");
  for (let i = 0; i < 6; i++) {
    const ask = card(page);
    if (await ask.isVisible().catch(() => false))
      await ask.getByRole("button", { name: "這次允許" }).click();
    await page.waitForTimeout(1000);
  }
  await page.screenshot({ path: `${SCREENS}/browser-drawer-closed-1440.png` });
  // the way in is the conversation's own ⋯ menu
  const head = page.locator(".top").getByRole("button", { name: "對話選項" });
  await head.click();
  await page.screenshot({ path: `${SCREENS}/live-menu-1440.png` });
  await page.getByRole("menuitem", { name: "Bot 的畫面" }).click();
  const drawer = page.locator(".ui-drawer");
  await expect(drawer).toContainText("Bot 的瀏覽器");
  await expect(
    drawer.getByRole("img", { name: /瀏覽器現在的畫面/ }),
  ).toBeVisible({ timeout: 15_000 });
  await expect(drawer).toContainText("店");
  await page.screenshot({ path: `${SCREENS}/browser-drawer-open-1440.png` });
  // the list of pictures in the title bar: the browser and every screen, the ones that cannot be looked at greyed
  await drawer.getByRole("button", { name: "要看哪一個" }).click();
  await expect(page.getByRole("listbox", { name: "要看哪一個" })).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/live-sources-1440.png` });
  await page.keyboard.press("Escape");
  // 我來操作: the person's click reaches the page (FR-br-14)
  await drawer.getByRole("button", { name: "我來操作" }).click();
  await expect(drawer).toContainText("你在操作");
  const shot = drawer.getByRole("img", { name: /瀏覽器現在的畫面/ });
  const w = Number(await shot.getAttribute("width"));
  const h = Number(await shot.getAttribute("height"));
  const box = await shot.boundingBox();
  if (!box || !w || !h) throw new Error("no picture to click");
  const sent = page.waitForResponse((r) => r.url().includes("/browser/input"));
  await page.mouse.click(
    box.x + (box.width * 150) / w,
    box.y + (box.height * 170) / h,
  );
  const reply = await sent;
  expect(reply.status(), await reply.text()).toBe(200);
  await expect(drawer).toContainText("paid", { timeout: 10_000 });
  await page.screenshot({ path: `${SCREENS}/browser-drawer-driving-1440.png` });
  await drawer.getByRole("button", { name: "交還給 Bot" }).click();
  await expect(drawer.getByRole("button", { name: "我來操作" })).toBeVisible();
  await page.setViewportSize({ width: 390, height: 844 });
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${SCREENS}/browser-drawer-open-390.png` });
  await drawer.getByRole("button", { name: "關閉" }).click();
  await expect(drawer).toHaveCount(0);
  await page
    .getByRole("button", { name: "停止" })
    .click()
    .catch(() => {});
  await site.stop();
  await svc.stop();
});

const FORUM = `<!doctype html><meta charset="utf-8"><title>論壇</title>
<h1>一篇文章</h1><textarea id="box" placeholder="寫回覆"></textarea>
<button id="go" onclick="var d=document.createElement('div');d.textContent=document.getElementById('box').value;var a=document.createElement('a');a.href='/c1';a.textContent='permalink';d.appendChild(a);document.getElementById('c').appendChild(d);document.getElementById('box').value=''">回覆</button>
<div id="c"></div>`;

// FR-br-17, FR-br-20, FR-br-22
test("a reply the Bot sent is in the post log, found by Bot and site", async ({
  page,
  context,
}) => {
  test.setTimeout(120_000);
  await page.setViewportSize({ width: 1440, height: 900 });
  const server = createServer((_req, res) => {
    res.setHeader("Content-Type", "text/html; charset=utf-8");
    res.end(FORUM);
  });
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
  const { port } = server.address() as AddressInfo;
  const url = `http://127.0.0.1:${port}/article`;
  const svc = await loopService(
    (_s, n): Move =>
      n === 0
        ? { call: [{ name: "browser", args: { action: "open", url } }] }
        : n === 1
          ? {
              call: [
                {
                  name: "browser",
                  args: {
                    action: "type",
                    text: "寫回覆",
                    value: "Nice article thanks",
                  },
                },
              ],
            }
          : n === 2
            ? {
                call: [
                  { name: "browser", args: { action: "click", text: "回覆" } },
                ],
              }
            : { say: "回覆好了。" },
  );
  await login(context);
  const bot = await loopBot(context, "Poster", svc, {
    // other specs may leave a small step limit on the shared defaults
    "bot.max_steps": 100,
  });
  await page.goto(`/#/chat/${bot}`);
  await say(page, "回覆這篇");
  for (let i = 0; i < 12; i++) {
    if (
      await card(page)
        .isVisible()
        .catch(() => false)
    )
      await card(page).getByRole("button", { name: "這次允許" }).click();
    const done = page.locator(".reply .text", { hasText: "回覆好了" });
    if ((await done.count()) > 0) break;
    await page.waitForTimeout(1500);
  }
  await expect(page.locator(".reply .text").last()).toContainText("回覆好了", {
    timeout: 30_000,
  });
  await page.goto("/#/manage/security");
  const row = page.locator(".ui-list-row", { hasText: "127.0.0.1" });
  await expect(row).toContainText("Poster");
  await expect(row).toContainText("Nice article");
  await expect(row.getByRole("link")).toHaveAttribute("href", /\/c1/);
  await row.scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${SCREENS}/browser-posts-1440.png` });
  // a site that never got a post matches nothing
  await page.getByLabel("網站").fill("nowhere.test");
  await expect(page.getByText("還沒有發文紀錄")).toBeVisible();
  await page.getByLabel("網站").fill("127.0.0.1");
  await expect(row).toBeVisible();
  await page.getByRole("button", { name: "Bot", exact: true }).click();
  await page.getByRole("option", { name: "Poster" }).click();
  await expect(row).toBeVisible();
  await page.setViewportSize({ width: 390, height: 844 });
  await page.waitForTimeout(300);
  await row.scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${SCREENS}/browser-posts-390.png` });
  await new Promise<void>((r) => server.close(() => r()));
  await svc.stop();
});
