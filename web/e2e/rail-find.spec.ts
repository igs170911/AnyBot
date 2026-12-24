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
test("one_search_finds_bots_by_name_or_description_and_conversations", async ({
  browser,
}) => {
  const { server, ctx, ids } = await start(browser, 9);
  try {
    const t = (await (
      await ctx.request.get(`/api/bots/${ids[4]}/thread`)
    ).json()) as { id: number };
    await ctx.request.put(`/api/threads/${t.id}`, {
      data: { title: "發票歸檔" },
    });
    const page = await ctx.newPage();
    await page.goto("/#/now");
    const box = page.getByLabel("搜尋 Bot 和對話");
    await box.fill("發票");
    await expect(rail(page).locator(".bot-row .name")).toHaveText(["助手3"]);
    const hit = rail(page).getByRole("link", { name: "發票歸檔" });
    await expect(hit).toContainText("助手5 · 對話名字相符");
    await page.screenshot({ path: `${SCREENS}/rail-find-1440.png` });
    await hit.click();
    await expect(page).toHaveURL(new RegExp(`#/chat/${ids[4]}/${t.id}$`));
    await expect(box).toHaveValue("");
    await expect(rail(page).locator(".bot-row")).toHaveCount(9);
    await box.fill("沒有這個");
    await expect(rail(page).getByText("沒有找到")).toBeVisible();
    await page.getByRole("button", { name: "清除", exact: true }).click();
    await expect(rail(page).locator(".bot-row")).toHaveCount(9);
    // Enter goes to the first one
    await box.fill("助手7");
    await box.press("Enter");
    await expect(page).toHaveURL(new RegExp(`#/chat/${ids[6]}`));
  } finally {
    await ctx.close();
    await server.stop();
  }
});

test("the_entries_stay_in_sight_however_many_bots_there_are", async ({
  browser,
}) => {
  const { server, ctx } = await start(browser, 14);
  try {
    const page = await ctx.newPage();
    await page.setViewportSize({ width: 1280, height: 720 });
    await page.goto("/#/now");
    await expect(rail(page).locator(".bot-row").first()).toBeVisible();
    for (const name of [/^現在/, "記憶", "檔案", "自動化"])
      await expect(rail(page).getByRole("link", { name })).toBeInViewport({
        ratio: 1,
      });
    await expect(
      rail(page).getByRole("button", { name: "管理" }),
    ).toBeInViewport({ ratio: 1 });
    // the list scrolls between them, and its last row can be reached
    const last = rail(page).locator(".bot-row").last();
    await last.scrollIntoViewIfNeeded();
    await expect(last).toBeInViewport({ ratio: 1 });
    await page.screenshot({ path: `${SCREENS}/rail-entries-720.png` });
  } finally {
    await ctx.close();
    await server.stop();
  }
});

test("on_a_phone_every_page_is_reached_by_tapping", async ({ browser }) => {
  const { server, ctx } = await start(browser, 1);
  try {
    const phone = await browser.newContext({
      baseURL: server.url,
      viewport: { width: 390, height: 844 },
      hasTouch: true,
      isMobile: true,
    });
    await login(phone, { bot: false });
    const page = await phone.newPage();
    await page.goto("/#/");
    const tabs = page.getByRole("navigation", { name: "主選單" });
    await tabs.getByRole("link", { name: "檔案" }).tap();
    await expect(page.locator(".pg-head h1")).toHaveText("檔案");
    for (const [name, title] of [
      ["記憶", "記憶"],
      ["日程", "自動化"],
      ["工作流", "自動化"],
      ["任務", "任務"],
      ["用量", "任務"],
      ["模型", "模型"],
      ["技能", "技能"],
      ["機器", "機器"],
      ["安全", "安全"],
      ["系統", "系統"],
    ] as const) {
      await tabs.getByRole("link", { name: "更多" }).tap();
      await expect(page.locator(".pg-head h1")).toHaveText("更多");
      await page
        .getByRole("main")
        .getByRole("link", { name, exact: true })
        .tap();
      await expect(page.locator(".pg-head h1")).toHaveText(title);
      // still one tap from everything else
      await expect(tabs).toBeInViewport({ ratio: 1 });
      expect(
        await page.evaluate(() => document.documentElement.scrollWidth),
      ).toBeLessThanOrEqual(390);
    }
    await tabs.getByRole("link", { name: "Bot", exact: true }).tap();
    await expect(page.locator(".ph-row")).toHaveCount(1);
    await phone.close();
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
    await expect(second).toHaveURL(/#\/now$/);
    await expect(second.getByRole("heading", { name: "現在" })).toBeVisible();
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
