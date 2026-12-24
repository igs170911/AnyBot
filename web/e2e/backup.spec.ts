import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import {
  type Browser,
  type BrowserContext,
  expect,
  type Page,
  test,
} from "@playwright/test";
import { login, SCREENS, startServer } from "./helpers";

// Their own servers: this spec restores and restarts.
const root = (name: string) =>
  path.resolve(import.meta.dirname, `../../target/e2e-backup-${name}`);

async function fresh(browser: Browser, name: string, key: string) {
  const dir = root(name);
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  // never the real keyring
  writeFileSync(path.join(dir, "master.key"), key.repeat(32), { mode: 0o600 });
  const server = await startServer(dir);
  const ctx = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
  });
  await login(ctx);
  return { server, ctx };
}

async function addSecret(ctx: BrowserContext, name: string) {
  const r = await ctx.request.post("/api/secrets", {
    data: { kind: "service_key", name, value: `sk-${name}-0123456789` },
  });
  expect(r.ok(), await r.text()).toBeTruthy();
}

async function card(page: Page) {
  const c = page.getByTestId("backup-card");
  await c.scrollIntoViewIfNeeded();
  return c;
}

// FR-set-22, FR-set-23, FR-set-24, NFR-set-5
test("back up, restore here, and restore another computer's backup with its key", async ({
  browser,
}) => {
  test.setTimeout(180_000);
  const a = await fresh(browser, "a", "ab");
  const b = await fresh(browser, "b", "cd");
  let bRunning = true;
  try {
    // the other computer: a secret, its recovery key, a backup to bring over
    await addSecret(b.ctx, "other-computer");
    const shown = await b.ctx.request.post("/api/secrets/recovery/show", {
      data: {},
    });
    const words = ((await shown.json()) as { words: string[] }).words.join(" ");
    // its settings come along: let them name the port the first one listens on
    const port = new URL(a.server.url).port;
    await b.ctx.request.put("/api/settings/server.port", {
      data: { value: Number(port) },
    });
    await b.ctx.request.post("/api/backups", { data: {} });
    let name = "";
    await expect
      .poll(async () => {
        const list = await b.ctx.request.get("/api/backups");
        const { items } = (await list.json()) as { items: { name: string }[] };
        name = items[0]?.name ?? "";
        return name;
      })
      .not.toBe("");
    const file = await b.ctx.request.get(`/api/backups/file/${name}`);
    const bytes = await file.body();
    await b.server.stop();
    bRunning = false;

    const page = await a.ctx.newPage();
    await page.goto("/#/manage/system");
    const c = await card(page);
    await expect(c.getByText("還沒備份過")).toBeVisible();
    await c.getByRole("button", { name: "立即備份" }).click();
    await expect(c.getByTestId("backup-last")).toContainText("上次 今天");
    await expect(c.getByRole("link", { name: "下載" })).toBeVisible();
    await c.getByRole("button", { name: "時間和資料夾" }).click();
    await page.screenshot({ path: `${SCREENS}/backup-card-1440.png` });

    // a change after the backup, then back to the backup: the change is gone
    const time = c.getByLabel("時間");
    await time.fill("05:30");
    await time.blur();
    await expect(page.getByText(/備份時間/)).toBeVisible();
    await c.getByRole("button", { name: "還原…" }).click();
    const dialog = page.getByRole("dialog", { name: "還原" });
    await expect(dialog.getByRole("radio", { name: /今天/ })).toBeChecked();
    await expect(dialog.getByRole("note")).toContainText("之後的變更會不見");
    await page.screenshot({ path: `${SCREENS}/backup-restore-1440.png` });
    await dialog.getByRole("button", { name: "還原並重新啟動" }).click();
    await expect(page.getByRole("dialog")).toHaveCount(0, { timeout: 30_000 });
    const back = await card(page);
    await back.getByRole("button", { name: "時間和資料夾" }).click();
    await expect(back.getByLabel("時間")).toHaveValue("04:00", {
      timeout: 30_000,
    });

    // the other computer's backup: its recovery key is asked for
    await back.getByRole("button", { name: "還原…" }).click();
    const d2 = page.getByRole("dialog", { name: "還原" });
    await d2.getByTestId("restore-file").setInputFiles({
      name,
      mimeType: "application/octet-stream",
      buffer: bytes,
    });
    await expect(d2.getByRole("radio", { name: /上傳的檔案/ })).toBeChecked();
    await d2.getByRole("button", { name: "還原並重新啟動" }).click();
    const box = d2.getByLabel("還原金鑰");
    await expect(box).toBeVisible();
    await box.fill(words);
    await page.screenshot({ path: `${SCREENS}/backup-key-1440.png` });
    await d2.getByRole("button", { name: "還原並重新啟動" }).click();
    // now the other computer's data: its sessions, so sign in again
    await expect(page.getByRole("dialog")).toHaveCount(0, { timeout: 30_000 });
    await login(a.ctx);
    await page.goto("/#/manage/security");
    // the page still shows the sign-in from before: load it again signed in
    await page.reload();
    await expect(page.getByText("other-computer")).toBeVisible();

    // the phone width
    await page.goto("/#/manage/system");
    await page.setViewportSize({ width: 390, height: 844 });
    await card(page);
    await page.screenshot({ path: `${SCREENS}/backup-card-390.png` });
    const wide = await page.evaluate(
      () => document.documentElement.scrollWidth > window.innerWidth,
    );
    expect(wide).toBe(false);
  } finally {
    await a.ctx.close();
    await b.ctx.close();
    await a.server.stop();
    if (bRunning) await b.server.stop();
  }
});
