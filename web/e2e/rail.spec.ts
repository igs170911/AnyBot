import { rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { type Browser, expect, type Page, test } from "@playwright/test";
import { login, makeBot, openSwitcher, SCREENS, startServer } from "./helpers";

// real husky answers (reasoning first) can take longer than the 30 s default under suite load
test.describe.configure({ timeout: 120_000 });

const DIR = path.resolve(import.meta.dirname, "../../target/e2e-rail-data");

type Ctx = Awaited<ReturnType<Browser["newContext"]>>;

const rail = (page: Page) => page.getByRole("navigation", { name: "側邊欄" });
const section = (page: Page, name: string) =>
  rail(page).getByRole("region", { name, exact: true });
const botRow = (page: Page, name: string) =>
  rail(page).locator(".bot-row", { hasText: name });

/** Section titles and the Bot names in the rail's lower block, in order. */
async function order(page: Page) {
  return rail(page)
    .locator(".rail-groups .group-toggle, .rail-groups .bot-row .name")
    .allTextContents();
}

async function api(
  ctx: Ctx,
  method: "post" | "put",
  url: string,
  data: object,
) {
  const r = await ctx.request[method](url, { data });
  expect(r.ok()).toBeTruthy();
  return (await r.json()) as { id: number };
}

async function start(browser: Browser) {
  rmSync(DIR, { recursive: true, force: true });
  const { mkdirSync } = await import("node:fs");
  mkdirSync(DIR, { recursive: true });
  // a key file keeps the run away from the real OS keyring
  writeFileSync(`${DIR}/master.key`, "ab".repeat(32), { mode: 0o600 });
  const server = await startServer(DIR);
  const ctx = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  await login(ctx);
  return { server, ctx };
}

async function seed(ctx: Ctx) {
  const ids: Record<string, number> = {};
  for (const n of ["小研", "寫作", "程式", "客服", "本機", "雜務"]) {
    ids[n] = await makeBot(ctx, n, ["husky"]);
  }
  // 小研 and 寫作 go in the grid, the rest are rows
  for (const [n, id] of Object.entries(ids)) {
    const pinned = n === "小研" || n === "寫作";
    await api(ctx, "put", `/api/bots/${id}`, { pinned });
  }
  return { ids };
}

test("rail_order_groups_and_screenshot", async ({ browser }) => {
  const { server, ctx } = await start(browser);
  const { ids } = await seed(ctx);
  try {
    const work = await api(ctx, "post", "/api/groups", { name: "工作" });
    const home = await api(ctx, "post", "/api/groups", { name: "家" });
    await api(ctx, "put", `/api/bots/${ids.程式}`, { group_id: work.id });
    await api(ctx, "put", `/api/bots/${ids.客服}`, { group_id: work.id });
    await api(ctx, "put", `/api/bots/${ids.本機}`, { group_id: home.id });
    const page = await ctx.newPage();
    await page.goto(`/#/chat/${ids.小研}`);
    await expect(page).toHaveURL(/#\/chat\/\d+\/\d+$/);
    const say = async (text: string) => {
      await page.getByLabel("訊息").fill(text);
      await page.getByLabel("訊息").press("Enter");
      await expect(page.locator(".reply .text")).not.toHaveText("", {
        timeout: 60_000,
      });
    };
    const fresh = async () => {
      const before = page.url();
      const box = await openSwitcher(page);
      await box.getByRole("button", { name: "新對話" }).click();
      await expect(page).not.toHaveURL(before);
    };
    await say("你好，請用一句話回");
    await fresh();
    await say("第二題：請用一句話介紹你自己");
    await fresh();
    const box = await openSwitcher(page);
    await expect(box.locator(".thread-row")).toHaveCount(3);
    await page.screenshot({ path: `${SCREENS}/rail-a-switcher.png` });
    await page.keyboard.press("Escape");
    await expect(box).toHaveCount(0);

    // the rail has only Bots; order: grid, then loose Bots, then each section
    await expect(rail(page).locator(".thread-row, .threads")).toHaveCount(0);
    const y = (loc: ReturnType<Page["locator"]>) =>
      loc
        .first()
        .boundingBox()
        .then((b) => b?.y ?? -1);
    const grid = await y(rail(page).locator(".pinned-grid"));
    const loose = await y(section(page, "Bot"));
    const g1 = await y(section(page, "工作"));
    const g2 = await y(section(page, "家"));
    expect([grid, loose, g1, g2]).toEqual(
      [...[grid, loose, g1, g2]].sort((a, b) => a - b),
    );
    expect(grid).toBeGreaterThanOrEqual(0);
    // the starter Bot is not pinned either (使用者 12-04: nothing is pinned on creation)
    expect(await order(page)).toEqual([
      "Bot",
      "起步 Bot",
      "雜務",
      "工作",
      "程式",
      "客服",
      "家",
      "本機",
    ]);
    // the title bar is 「Bot ／ 對話 ▾」 and a menu
    await expect(page.locator(".top .bot-pill-name")).toHaveText("小研");
    await expect(
      page.locator(".top").getByRole("button", { name: "對話選項" }),
    ).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/rail.png` });
    await page.screenshot({ path: `${SCREENS}/rail-a.png` });
  } finally {
    await ctx.close();
    await server.stop();
  }
});

// FR-bot-27
test("move_collapse_delete_and_other_tab", async ({ browser }) => {
  const { server, ctx } = await start(browser);
  const { ids } = await seed(ctx);
  try {
    const page = await ctx.newPage();
    const other = await ctx.newPage();
    await page.goto(`/#/chat/${ids.小研}`);
    await other.goto(`/#/chat/${ids.小研}`);
    await page.bringToFront();
    // with no section yet the menu asks for the name at once
    await botRow(page, "雜務").hover();
    await botRow(page, "雜務")
      .getByRole("button", { name: "雜務 選項" })
      .click();
    await page.getByRole("menuitem", { name: "移至新分區" }).click();
    await page.getByLabel("分區名稱").fill("工作");
    await page.getByRole("button", { name: "建立" }).click();
    await expect(
      section(page, "工作").getByRole("link", { name: "雜務" }),
    ).toBeVisible();
    // the other tab sees it without a reload
    await expect(
      section(other, "工作").getByRole("link", { name: "雜務" }),
    ).toBeVisible();

    // single click folds, and the fold survives a reload
    await section(page, "工作").getByRole("button", { name: /^工作/ }).click();
    await expect(section(page, "工作").getByRole("link")).toHaveCount(0);
    await page.reload();
    await expect(
      section(page, "工作").getByRole("button", { name: /^工作/ }),
    ).toBeVisible();
    await expect(section(page, "工作").getByRole("link")).toHaveCount(0);
    await section(page, "工作").getByRole("button", { name: /^工作/ }).click();

    // double click renames in place
    await section(page, "工作")
      .getByRole("button", { name: /^工作/ })
      .dblclick();
    await page.getByLabel("分區名稱").fill("事務");
    await page.getByLabel("分區名稱").press("Enter");
    await expect(section(page, "事務")).toBeVisible();

    // drag a Bot row onto a section
    await botRow(page, "程式").dragTo(
      section(page, "事務").locator(".group-head"),
    );
    await expect(
      section(page, "事務").getByRole("link", { name: "程式" }),
    ).toBeVisible();

    // up/down, with a second section
    await rail(page).getByRole("button", { name: "新增" }).click();
    await page.getByRole("menuitem", { name: "新增分區" }).click();
    await page.getByLabel("分區名稱").fill("家");
    await page.getByRole("button", { name: "建立" }).click();
    await expect(section(page, "家")).toBeVisible();
    await section(page, "家").locator(".group-head").hover();
    await section(page, "家")
      .getByRole("button", { name: "分區選項 家" })
      .click();
    await page.getByRole("menuitem", { name: "上移" }).click();
    await expect
      .poll(() => order(page))
      .toEqual(expect.arrayContaining(["家", "事務"]));

    // delete: the Bots come back to the "Bot" block
    await section(page, "事務").locator(".group-head").hover();
    await section(page, "事務")
      .getByRole("button", { name: "分區選項 事務" })
      .click();
    await page.getByRole("menuitem", { name: "刪除" }).click();
    await expect(page.getByText("裡面的 Bot 會回到沒有分區")).toBeVisible();
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "刪除" })
      .click();
    await expect(section(page, "事務")).toHaveCount(0);
    await expect(
      section(page, "Bot").getByRole("link", { name: "雜務" }),
    ).toBeVisible();
    await expect(
      section(page, "Bot").getByRole("link", { name: "程式" }),
    ).toBeVisible();
  } finally {
    await ctx.close();
    await server.stop();
  }
});
