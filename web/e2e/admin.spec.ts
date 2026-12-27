import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import path from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { login, PASSWORD, SCREENS, startServer } from "./helpers";

// Its own server: this spec changes the password, the port and restarts.
const DIR = path.resolve(import.meta.dirname, "../../target/e2e-admin-data");
/** The version this AnyBot was built as: raised for every release, so never written here. */
const VERSION = JSON.parse(
  readFileSync(
    path.resolve(import.meta.dirname, "../../desktop/tauri.conf.json"),
    "utf8",
  ),
).version as string;

function freePort(): Promise<number> {
  return new Promise((resolve) => {
    const s = createServer();
    s.listen(0, "127.0.0.1", () => {
      const port = (s.address() as { port: number }).port;
      s.close(() => resolve(port));
    });
  });
}

/** 連線、密碼、診斷 are folded into 「連線、更新、診斷」 (FR-set-UX). */
async function openMore(page: Page) {
  await page.getByRole("button", { name: "連線、更新、診斷" }).click();
}

test("appearance, password, port and restart on the system page", async ({
  browser,
}) => {
  test.setTimeout(120_000);
  rmSync(DIR, { recursive: true, force: true });
  mkdirSync(DIR, { recursive: true });
  // never the real keyring
  writeFileSync(path.join(DIR, "master.key"), "ab".repeat(32));
  const server = await startServer(DIR);
  try {
    const ctx = await browser.newContext({
      baseURL: server.url,
      viewport: { width: 1440, height: 900 },
    });
    await login(ctx);
    const page = await ctx.newPage();
    await page.goto("/#/manage/system");

    // FR-set-10: accent, density and chat colour, kept for this device
    await page.getByRole("radio", { name: "靛藍" }).check();
    await page.getByRole("radio", { name: "緊湊" }).check();
    await page.getByRole("radio", { name: "安靜" }).check();
    const html = page.locator("html");
    await expect(html).toHaveAttribute("data-accent", "indigo");
    await expect(html).toHaveAttribute("data-density", "compact");
    await page.waitForTimeout(500);
    await page.reload();
    await expect(page.getByRole("radio", { name: "靛藍" })).toBeChecked();
    await expect(html).toHaveAttribute("data-accent", "indigo");
    await expect(html).toHaveAttribute("data-chat", "quiet");
    await page.screenshot({ path: `${SCREENS}/admin-system-1440.png` });
    const other = await browser.newContext({ baseURL: server.url });
    await login(other);
    const second = await other.newPage();
    await second.goto("/#/manage/system");
    await expect(second.getByRole("radio", { name: "黏土" })).toBeChecked();
    await expect(second.locator("html")).toHaveAttribute("data-accent", "clay");
    // back to the defaults for the screenshots that follow
    await page.getByRole("radio", { name: "黏土" }).check();
    await page.getByRole("radio", { name: "寬鬆" }).check();

    await openMore(page);
    await expect(page.getByTestId("update-card")).toContainText(VERSION);
    await page.getByRole("button", { name: "檢查", exact: true }).click();
    await expect(page.locator(".sys-stack [role=status]")).toHaveText("正常");
    await page
      .getByRole("button", { name: "送一個測試事件" })
      .scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${SCREENS}/admin-diag-1440.png` });
    await page.getByLabel("連接埠").scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${SCREENS}/admin-connection-1440.png` });

    // FR-set-17: a wrong old password changes nothing; the right one signs the other device out
    await page.getByRole("button", { name: "改密碼" }).click();
    const dialog = page.getByRole("dialog");
    await dialog.getByLabel("舊密碼").fill("not-the-password");
    await dialog.getByLabel("新密碼（至少 8 個字）").fill("brand-new-pass");
    await page.screenshot({ path: `${SCREENS}/admin-password-1440.png` });
    await dialog.getByRole("button", { name: "改密碼" }).click();
    await expect(dialog.getByText("密碼不對")).toBeVisible();
    await dialog.getByLabel("舊密碼").fill(PASSWORD);
    await dialog.getByRole("button", { name: "改密碼" }).click();
    await expect(page.getByRole("dialog")).toHaveCount(0);
    await expect(page.getByText(/已改密碼/)).toBeVisible();
    expect((await other.request.get("/api/devices")).status()).toBe(401);
    await other.close();

    // FR-set-18: a new port, then restart: the page comes back on it
    const port = await freePort();
    const field = page.getByLabel("連接埠");
    await field.fill(String(port));
    await field.press("Enter");
    await expect(page.getByText(`重新啟動後改用 ${port}`)).toBeVisible();
    await page.getByRole("button", { name: "重新啟動" }).click();
    await page.screenshot({ path: `${SCREENS}/admin-restart-1440.png` });
    await page
      .getByRole("dialog")
      .getByRole("button", { name: "重新啟動" })
      .click();
    await page.waitForURL(new RegExp(`:${port}/`), { timeout: 30_000 });
    await expect(page.getByRole("heading", { name: "系統" })).toBeVisible({
      timeout: 30_000,
    });
    await openMore(page);
    await expect(page.getByLabel("連接埠")).toHaveValue(String(port));
    await expect(page.getByText(/重新啟動後改用/)).toHaveCount(0);

    // the phone width
    await page.setViewportSize({ width: 390, height: 844 });
    await page.getByRole("radio", { name: "靛藍" }).scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${SCREENS}/admin-system-390.png` });
    await page.getByLabel("連接埠").scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${SCREENS}/admin-connection-390.png` });
    const wide = await page.evaluate(
      () => document.documentElement.scrollWidth > window.innerWidth,
    );
    expect(wide).toBe(false);
    await ctx.close();
  } finally {
    await server.stop();
  }
});
