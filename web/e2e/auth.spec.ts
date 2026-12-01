import { expect, test } from "@playwright/test";
import { login, PASSWORD, SCREENS } from "./helpers";

test("set_password_then_login", async ({ page, context }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "設定密碼" })).toBeVisible();
  await page.getByLabel("密碼", { exact: true }).fill(PASSWORD);
  await page.getByLabel("再輸入一次").fill(PASSWORD);
  await page.getByRole("button", { name: "設定" }).click();
  await expect(page.getByRole("heading", { name: "接一個模型" })).toBeVisible();

  await context.request.post("/api/auth/logout");
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "登入" })).toBeVisible();
  await page.screenshot({ path: `${SCREENS}/login.png` });
  await page.getByLabel("密碼").fill("wrong-password");
  await page.getByRole("button", { name: "登入" }).click();
  await expect(page.getByRole("alert")).toHaveText("密碼不對");
  await page.getByLabel("密碼").fill(PASSWORD);
  await page.getByRole("button", { name: "登入" }).click();
  await expect(page.getByRole("heading", { name: "接一個模型" })).toBeVisible();
  await login(context);
});
