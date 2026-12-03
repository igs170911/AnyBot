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
