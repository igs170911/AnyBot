import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { expect, test } from "@playwright/test";
import { login, PASSWORD, SCREENS, startServer } from "./helpers";

// Its own throwaway server: on the shared one another spec may already have
// set the password, and this spec is about the very first visit.
const DIR = path.resolve(import.meta.dirname, "../../target/e2e-auth-data");

test("set_password_then_login", async ({ browser }) => {
  rmSync(DIR, { recursive: true, force: true });
  mkdirSync(DIR, { recursive: true });
  // a key file keeps the run away from the real OS keyring
  writeFileSync(`${DIR}/master.key`, "ab".repeat(32), { mode: 0o600 });
  const server = await startServer(DIR);
  const context = await browser.newContext({ baseURL: server.url });
  try {
    const page = await context.newPage();
    await page.goto("/");
    await expect(page.getByRole("heading", { name: "設定密碼" })).toBeVisible();
    await page.getByLabel("密碼", { exact: true }).fill(PASSWORD);
    await page.getByLabel("再輸入一次").fill(PASSWORD);
    await page.getByRole("button", { name: "設定" }).click();
    await expect(
      page.getByRole("heading", { name: "接一個模型" }),
    ).toBeVisible();

    await context.request.post("/api/auth/logout");
    await page.goto("/");
    await expect(page.getByRole("heading", { name: "登入" })).toBeVisible();
    await page.screenshot({ path: `${SCREENS}/login.png` });
    await page.getByLabel("密碼").fill("wrong-password");
    await page.getByRole("button", { name: "登入" }).click();
    await expect(page.getByRole("alert")).toHaveText("密碼不對");
    await page.getByLabel("密碼").fill(PASSWORD);
    await page.getByRole("button", { name: "登入" }).click();
    await expect(
      page.getByRole("heading", { name: "接一個模型" }),
    ).toBeVisible();
    await login(context);
  } finally {
    await context.close();
    await server.stop();
  }
});
