import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { type Browser, expect, type Page, test } from "@playwright/test";
import { login, SCREENS, startServer } from "./helpers";

const DIR = path.resolve(import.meta.dirname, "../../target/e2e-railfind-data");
const rail = (page: Page) => page.getByRole("navigation", { name: "側邊欄" });

async function start(browser: Browser, count: number) {
  rmSync(DIR, { recursive: true, force: true });
  mkdirSync(DIR, { recursive: true });
  writeFileSync(`${DIR}/master.key`, "ab".repeat(32), { mode: 0o600 });
  const server = await startServer(DIR);
  const ctx = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  await login(ctx, { bot: false });
  const ids: number[] = [];
  for (let i = 1; i <= count; i++) {
    const r = await ctx.request.post("/api/bots", {
      data: { name: `助手${i}` },
    });
    const id = ((await r.json()) as { id: number }).id;
    ids.push(id);
    // a new Bot takes only its name; the description is a later edit
    const d = await ctx.request.put(`/api/bots/${id}`, {
      data: { description: i === 3 ? "專門整理發票" : `雜項${i}` },
    });
    expect(d.ok()).toBeTruthy();
  }
  return { server, ctx, ids };
}

// FR-bot-2
test("bot_filter_shows_only_above_eight_and_finds_name_or_description", async ({
  browser,
}) => {
  const { server, ctx } = await start(browser, 8);
  try {
    const page = await ctx.newPage();
    await page.goto("/#/");
    await expect(rail(page).locator(".bot-row").first()).toBeVisible();
    await expect(page.getByLabel("找 Bot")).toHaveCount(0);
    const r = await ctx.request.post("/api/bots", {
      data: { name: "會計" },
    });
    const id = ((await r.json()) as { id: number }).id;
    await ctx.request.put(`/api/bots/${id}`, {
      data: { description: "月底結帳" },
    });
    await page.reload();
    const box = page.getByLabel("找 Bot");
    await expect(box).toBeVisible();
    await box.fill("發票");
    await expect(rail(page).locator(".bot-row .name")).toHaveText(["助手3"]);
    await box.fill("會計");
    await expect(rail(page).locator(".bot-row .name")).toHaveText(["會計"]);
    await page.screenshot({ path: `${SCREENS}/rail-find-1440.png` });
    await box.fill("沒有這個");
    await expect(rail(page).getByText("沒有符合的 Bot")).toBeVisible();
    await page.getByRole("button", { name: "清除", exact: true }).click();
    await expect(rail(page).locator(".bot-row")).toHaveCount(9); // 8 made + 會計; new Bots are never pinned
  } finally {
    await ctx.close();
    await server.stop();
  }
});

// FR-bot-4
test("each_device_returns_to_its_last_bot", async ({ browser }) => {
  const { server, ctx, ids } = await start(browser, 3);
  try {
    const page = await ctx.newPage();
    await page.goto(`/#/chat/${ids[1]}`);
    await expect(page).toHaveURL(new RegExp(`#/chat/${ids[1]}`));
    await expect
      .poll(async () => {
        const r = await ctx.request.get("/api/settings/device.last_bot");
        return ((await r.json()) as { value: number }).value;
      })
      .toBe(ids[1]);
    await page.goto("/#/");
    await expect(page).toHaveURL(new RegExp(`#/chat/${ids[1]}`));
    // another device (a new login) has no last Bot yet
    const other = await browser.newContext({
      baseURL: server.url,
      viewport: { width: 1440, height: 900 },
    });
    await login(other, { bot: false });
    const second = await other.newPage();
    await second.goto("/#/");
    await expect(second.getByText("選一個 Bot 開始")).toBeVisible();
    await other.close();
  } finally {
    await ctx.close();
    await server.stop();
  }
});

// FR-bot-2
test("phone_list_finds_by_description", async ({ browser }) => {
  const { server, ctx } = await start(browser, 3);
  try {
    const phone = await browser.newContext({
      baseURL: server.url,
      viewport: { width: 390, height: 844 },
    });
    await login(phone, { bot: false });
    const page = await phone.newPage();
    await page.goto("/#/");
    await page.getByLabel("搜尋 Bot 和對話").fill("發票");
    await expect(page.locator(".ph-row")).toHaveCount(1);
    await expect(page.locator(".ph-row b")).toHaveText("助手3");
    await page.screenshot({ path: `${SCREENS}/rail-find-phone-390.png` });
    await phone.close();
  } finally {
    await ctx.close();
    await server.stop();
  }
});
