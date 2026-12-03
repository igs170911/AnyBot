import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { expect, test } from "@playwright/test";
import { login, SCREENS, startServer } from "./helpers";

const DIR = path.resolve(import.meta.dirname, "../../target/e2e-botpack-data");
const OUT = path.resolve(import.meta.dirname, "../../target/e2e-botpack-files");

// FR-bot-7, FR-bot-8, FR-bot-9
test("copy_export_import_a_bot_from_the_rail", async ({ browser }) => {
  rmSync(DIR, { recursive: true, force: true });
  mkdirSync(DIR, { recursive: true });
  mkdirSync(OUT, { recursive: true });
  writeFileSync(`${DIR}/master.key`, "ab".repeat(32), { mode: 0o600 });
  const server = await startServer(DIR);
  const ctx = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  try {
    await login(ctx, { bot: false });
    const made = await ctx.request.post("/api/bots", {
      data: { name: "小研" },
    });
    const id = ((await made.json()) as { id: number }).id;
    await ctx.request.put(`/api/settings/bot.permission_mode?bot=${id}`, {
      data: { value: "allow_all" },
    });
    const page = await ctx.newPage();
    await page.goto("/#/");
    const rail = page.getByRole("navigation", { name: "側邊欄" });
    const menu = async () => {
      await rail.getByRole("button", { name: "小研 選項" }).click();
    };
    // copy
    await menu();
    await page.screenshot({ path: `${SCREENS}/botpack-menu-1440.png` });
    await page.getByRole("menuitem", { name: "複製 Bot" }).click();
    await expect(
      rail.getByRole("link", { name: "小研（副本）" }),
    ).toBeVisible();
    // export: a file that has the settings and no secrets
    await menu();
    const [download] = await Promise.all([
      page.waitForEvent("download"),
      page.getByRole("menuitem", { name: /匯出 Bot/ }).click(),
    ]);
    expect(download.suggestedFilename()).toBe("小研.anybot");
    const file = `${OUT}/小研.anybot`;
    await download.saveAs(file);
    const pack = JSON.parse(readFileSync(file, "utf8"));
    expect(pack.settings["bot.permission_mode"]).toBe("allow_all");
    // import: new Bot, permissions tightened, its settings open
    await rail.getByRole("button", { name: "新增" }).click();
    const [chooser] = await Promise.all([
      page.waitForEvent("filechooser"),
      page.getByRole("menuitem", { name: "匯入 Bot…" }).click(),
    ]);
    await chooser.setFiles(file);
    await expect(page).toHaveURL(/#\/manage\/bot\/\d+$/);
    await expect(page.getByLabel("名字")).toHaveValue("小研（2）");
    const newId = Number(page.url().split("/").pop());
    const mode = await ctx.request.get(
      `/api/settings/bot.permission_mode?bot=${newId}`,
    );
    expect(((await mode.json()) as { value: string }).value).toBe("rules");
    await page.screenshot({ path: `${SCREENS}/botpack-imported-1440.png` });
    // a file that is not a Bot file is refused with a reason
    writeFileSync(`${OUT}/bad.anybot`, "{ not json");
    await page.goto("/#/");
    await rail.getByRole("button", { name: "新增" }).click();
    const [c2] = await Promise.all([
      page.waitForEvent("filechooser"),
      page.getByRole("menuitem", { name: "匯入 Bot…" }).click(),
    ]);
    await c2.setFiles(`${OUT}/bad.anybot`);
    await expect(page.getByText("這不是 Bot 檔")).toBeVisible();
  } finally {
    await ctx.close();
    await server.stop();
  }
});

test("phone_has_import_and_manage_header_menu_has_copy", async ({
  browser,
}) => {
  rmSync(DIR, { recursive: true, force: true });
  mkdirSync(DIR, { recursive: true });
  writeFileSync(`${DIR}/master.key`, "ab".repeat(32), { mode: 0o600 });
  const server = await startServer(DIR);
  const ctx = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 390, height: 844 },
  });
  try {
    await login(ctx, { bot: false });
    const made = await ctx.request.post("/api/bots", {
      data: { name: "小研" },
    });
    const id = ((await made.json()) as { id: number }).id;
    const page = await ctx.newPage();
    await page.goto("/#/");
    await expect(
      page.getByRole("button", { name: "匯入 Bot 檔案" }),
    ).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/botpack-phone-390.png` });
    await page.goto(`/#/manage/bot/${id}`);
    await page.getByRole("button", { name: "更多" }).first().click();
    await expect(
      page.getByRole("menuitem", { name: "複製 Bot" }),
    ).toBeVisible();
    await expect(
      page.getByRole("menuitem", { name: /匯出 Bot/ }),
    ).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/botpack-manage-menu-390.png` });
  } finally {
    await ctx.close();
    await server.stop();
  }
});
