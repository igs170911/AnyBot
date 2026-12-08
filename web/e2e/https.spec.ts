import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { expect, test } from "@playwright/test";
import { login, SCREENS, startServer, type TestServer } from "./helpers";

const DIR = path.resolve(import.meta.dirname, "../../target/e2e-https-data");

let server: TestServer;

test.beforeAll(async () => {
  rmSync(DIR, { recursive: true, force: true });
  mkdirSync(DIR, { recursive: true });
  // a key file keeps the run away from the real OS keyring
  writeFileSync(`${DIR}/master.key`, "cd".repeat(32), { mode: 0o600 });
  server = await startServer(DIR);
});

test.afterAll(async () => {
  await server.stop();
});

// FR-set-19
test("https_card_off_on_and_trust_steps", async ({ browser }) => {
  const ctx = await browser.newContext({
    baseURL: server.url,
    viewport: { width: 1440, height: 900 },
    ignoreHTTPSErrors: true,
  });
  await login(ctx);
  const page = await ctx.newPage();
  await page.goto("/#/manage/system/more");
  await expect(page.getByText("http", { exact: true })).toBeVisible();
  await expect(page.getByText("安裝成 App")).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/https-off.png` });

  // switch on: the new address and a button to go there appear
  await page.getByRole("switch", { name: "https" }).click();
  await expect(
    page.getByRole("button", { name: /前往 https 網址/ }),
  ).toBeVisible();

  // plain http is now sent to https, except the root downloads
  // (this computer opening itself on 127.0.0.1 stays on http: ask as another name)
  const port = new URL(server.url).port;
  const moved = await ctx.request.get("/api/auth/state", {
    maxRedirects: 0,
    headers: { host: `anybot.test:${port}` },
  });
  expect(moved.status()).toBe(308);
  const httpsBase = server.url.replace("http://", "https://");
  expect(moved.headers().location).toBe(
    `https://anybot.test:${port}/api/auth/state`,
  );
  const cer = await ctx.request.get("/anybot-root.cer", { maxRedirects: 0 });
  expect(cer.status()).toBe(200);
  expect(cer.headers()["content-type"]).toBe("application/x-x509-ca-cert");

  // on https this device counts as trusted; the card matches the design
  await page.goto(`${httpsBase}/#/manage/system/more`);
  await expect(page.getByText("這台已信任")).toBeVisible();
  await expect(page.getByText(/SHA-256 /)).toBeVisible();
  await expect(page.getByText(/快到期會自動重發/)).toBeVisible();
  const qr = page.getByAltText("下載根憑證的 QR code");
  await expect(qr).toBeVisible();
  expect(
    await qr.evaluate((i: HTMLImageElement) => i.naturalWidth),
  ).toBeGreaterThan(0);
  // a Mac installs the profile by clicking; Terminal people get one line under a fold
  await page.getByLabel("Mac", { exact: true }).click();
  await expect(page.getByRole("link", { name: /下載描述檔/ })).toBeVisible();
  await expect(page.getByText(/搜尋「描述檔」/)).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/https-on.png` });
  await page.getByRole("button", { name: /會用終端機/ }).click();
  await expect(page.getByText(/add-trusted-cert/)).toBeVisible();
  await expect(page.getByRole("button", { name: "複製指令" })).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/https-mac-terminal.png` });
  const pem = await ctx.request.get("/anybot-root.pem", { maxRedirects: 0 });
  expect(pem.status()).toBe(200);

  await page.getByLabel("iPhone／iPad").click();
  await expect(page.getByRole("link", { name: /下載描述檔/ })).toBeVisible();
  await expect(page.getByText(/憑證信任設定/)).toBeVisible();
  await expect(qr).toHaveAttribute("src", /kind=mobileconfig/);
  await page.screenshot({ path: `${SCREENS}/https-iphone.png` });

  // switch off again: no restart, plain http works as before
  await page.getByRole("switch", { name: "https" }).click();
  await expect(page.getByText("http", { exact: true })).toBeVisible();
  const back = await ctx.request.get("/api/auth/state", {
    maxRedirects: 0,
    headers: { host: `anybot.test:${port}` },
  });
  expect(back.status()).toBe(200);
  await ctx.close();
});
