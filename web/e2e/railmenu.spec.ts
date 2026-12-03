import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { type Browser, expect, type Page, test } from "@playwright/test";
import { login, SCREENS, startServer } from "./helpers";

/** The rail's pinned grid, the Bot menu's 刪除 and the rail without 任務 (#374). */

const DIR = path.resolve(import.meta.dirname, "../../target/e2e-railmenu-data");

type Ctx = Awaited<ReturnType<Browser["newContext"]>>;

const rail = (page: Page) => page.getByRole("navigation", { name: "側邊欄" });

async function start(browser: Browser, dark = false) {
  const dir = `${DIR}${dark ? "-dark" : ""}`;
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  // a key file keeps the run away from the real OS keyring
  writeFileSync(`${dir}/master.key`, "ab".repeat(32), { mode: 0o600 });
  const server = await startServer(dir);
  const ctx = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
    colorScheme: dark ? "dark" : "light",
  });
  await login(ctx, { bot: false });
  return { server, ctx };
}

async function bot(ctx: Ctx, name: string, pinned: boolean) {
  const r = await ctx.request.post("/api/bots", { data: { name } });
  const { id } = (await r.json()) as { id: number };
  if (pinned) await ctx.request.put(`/api/bots/${id}`, { data: { pinned } });
  return id;
}

/** How far the centre of the grid's last cell is from the centre of the grid. */
async function lastOffCentre(page: Page) {
  const grid = await rail(page).locator(".pinned-grid").boundingBox();
  const last = await rail(page).locator(".pinned-grid li").last().boundingBox();
  if (!grid || !last) throw new Error("no pinned grid");
  return Math.abs(last.x + last.width / 2 - (grid.x + grid.width / 2));
}

test("pinned_grid_centres_the_odd_one", async ({ browser }) => {
  const { server, ctx } = await start(browser);
  try {
    const first = await bot(ctx, "小研", true);
    await bot(ctx, "散步", false);
    const page = await ctx.newPage();
    await page.goto(`/#/chat/${first}`);
    const cells = rail(page).locator(".pinned-grid li");
    await expect(cells).toHaveCount(1);
    expect(await lastOffCentre(page)).toBeLessThanOrEqual(1);
    await rail(page).screenshot({ path: `${SCREENS}/railmenu-pinned-1.png` });

    await bot(ctx, "寫作", true);
    await page.reload();
    await expect(cells).toHaveCount(2);
    // two side by side: the second sits right of the middle
    expect(await lastOffCentre(page)).toBeGreaterThan(20);

    await bot(ctx, "程式", true);
    await page.reload();
    await expect(cells).toHaveCount(3);
    expect(await lastOffCentre(page)).toBeLessThanOrEqual(1);
    const [a, c] = [
      await cells.first().boundingBox(),
      await cells.last().boundingBox(),
    ];
    expect(c?.width).toBeCloseTo(a?.width ?? 0, 0);
    await page.screenshot({ path: `${SCREENS}/railmenu-pinned-3.png` });
  } finally {
    await ctx.close();
    await server.stop();
  }
});

test("rail_bot_menu_deletes_with_the_manage_dialog_and_undoes", async ({
  browser,
}) => {
  const { server, ctx } = await start(browser);
  try {
    const keep = await bot(ctx, "小研", true);
    await bot(ctx, "寫作", false);
    const page = await ctx.newPage();
    await page.goto(`/#/chat/${keep}`);
    const row = rail(page).locator(".bot-row", { hasText: "寫作" });
    await row.hover();
    await row.getByRole("button", { name: "寫作 選項" }).click();
    const menu = page.getByRole("menu", { name: "寫作 選項" });
    await expect(menu.getByRole("menuitem").last()).toHaveText("刪除");
    await page.screenshot({ path: `${SCREENS}/railmenu-bot-menu.png` });
    await menu.getByRole("menuitem", { name: "刪除" }).click();
    const dlg = page.getByRole("dialog", { name: "刪除" });
    await expect(dlg).toContainText("刪除 寫作？");
    await expect(dlg).toContainText("0 段對話");
    await page.screenshot({ path: `${SCREENS}/railmenu-delete-dialog.png` });
    await dlg.getByRole("button", { name: "刪除" }).click();
    await expect(row).toHaveCount(0);
    const toast = page.locator(".toast");
    await expect(toast).toContainText("已刪除 寫作");
    await page.screenshot({ path: `${SCREENS}/railmenu-deleted-toast.png` });
    await toast.getByRole("button", { name: "復原" }).click();
    await expect(row).toHaveCount(1);
  } finally {
    await ctx.close();
    await server.stop();
  }
});

test("phone_manage_delete_dialog", async ({ browser }) => {
  const { server, ctx } = await start(browser);
  try {
    const id = await bot(ctx, "寫作", false);
    const page = await ctx.newPage();
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto(`/#/manage/bot/${id}`);
    await page
      .getByRole("button", { name: "更多", exact: true })
      .first()
      .click();
    await page.getByRole("menuitem", { name: "刪除" }).click();
    await expect(page.getByRole("dialog", { name: "刪除" })).toBeVisible();
    await page.screenshot({
      path: `${SCREENS}/railmenu-phone-delete-dialog.png`,
    });
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "刪除" })
      .click();
    await expect(page.locator(".toast")).toContainText("已刪除 寫作");
    await page.locator(".toast").getByRole("button", { name: "復原" }).click();
    await expect(page).toHaveURL(new RegExp(`#/manage/bot/${id}$`));
  } finally {
    await ctx.close();
    await server.stop();
  }
});

test("no_tasks_entry_in_the_rail_or_the_phone_home", async ({ browser }) => {
  const { server, ctx } = await start(browser);
  try {
    const id = await bot(ctx, "小研", true);
    const page = await ctx.newPage();
    await page.goto(`/#/chat/${id}`);
    await expect(rail(page).getByRole("link", { name: "檔案" })).toBeVisible();
    await expect(rail(page).getByRole("link", { name: "任務" })).toHaveCount(0);
    await page.screenshot({ path: `${SCREENS}/railmenu-rail-no-tasks.png` });
    // the page itself still opens from its old link
    await page.goto("/#/activity");
    await expect(page.locator("header .title")).toHaveText("任務");

    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto("/#/");
    const tabs = page.getByRole("navigation", { name: "主選單" });
    await expect(tabs.getByRole("link", { name: "檔案" })).toBeVisible();
    await expect(tabs.getByRole("link", { name: "任務" })).toHaveCount(0);
    await page.screenshot({
      path: `${SCREENS}/railmenu-phone-home-no-tasks.png`,
    });
  } finally {
    await ctx.close();
    await server.stop();
  }
});

/** Every menu wears one look: check it in the dark theme too. */
test("menus_in_the_dark", async ({ browser }) => {
  const { server, ctx } = await start(browser, true);
  try {
    const first = await bot(ctx, "小研", true);
    await bot(ctx, "寫作", false);
    await ctx.request.post("/api/groups", { data: { name: "工作" } });
    const page = await ctx.newPage();
    await page.goto(`/#/chat/${first}`);
    const row = rail(page).locator(".bot-row", { hasText: "寫作" });
    await row.hover();
    await row.getByRole("button", { name: "寫作 選項" }).click();
    await page.getByRole("menuitem", { name: "移至", exact: true }).click();
    await expect(page.getByRole("menu", { name: "移至" })).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/railmenu-dark-bot-menu.png` });
    await page.keyboard.press("Escape");
    const you = rail(page).getByRole("button", { name: "你", exact: true });
    await you.click();
    await expect(page.getByRole("menu")).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/railmenu-dark-you-menu.png` });
  } finally {
    await ctx.close();
    await server.stop();
  }
});
